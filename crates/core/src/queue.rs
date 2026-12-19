//! 任务队列与并发调度。
//!
//! * 单一工作线程池，容量 = `Limits::max_parallel`（移动端默认 2，桌面端按核数，最高 4）。
//! * 优先级：数值越大越先执行；同优先级按提交顺序。
//! * 取消：排队中的直接出队并置为 cancelled；运行中的通过取消令牌让引擎主动结束。
//! * 重试：失败/取消的任务可复制为新任务重新入队（保留原记录以便追溯）。
//! * 断电恢复：进程重启后，`queued`/`running` 的历史任务会被标记为失败并说明原因，
//!   不会伪造继续执行。

use crate::error::CoreError;
use crate::model::{now_rfc3339, Job, JobState, Limits};
use crate::registry::Registry;
use crate::runner::{execute, ExecuteOptions};
use crate::store::Store;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type EventSink = Arc<dyn Fn(&Job) + Send + Sync>;

struct Shared {
    pending: Vec<(i32, u64, Job)>,
    running: HashMap<String, Arc<AtomicBool>>,
    active: usize,
    stop: bool,
    seq: u64,
}

pub struct Scheduler {
    inner: Arc<Inner>,
}

struct Inner {
    shared: Mutex<Shared>,
    cv: Condvar,
    registry: Arc<Registry>,
    store: Arc<Store>,
    limits: Mutex<Limits>,
    events: Mutex<Option<EventSink>>,
    workers_hint: AtomicU64,
}

impl Scheduler {
    pub fn new(registry: Arc<Registry>, store: Arc<Store>, limits: Limits) -> Arc<Self> {
        let parallel = limits.max_parallel.max(1);
        let inner = Arc::new(Inner {
            shared: Mutex::new(Shared {
                pending: Vec::new(),
                running: HashMap::new(),
                active: 0,
                stop: false,
                seq: 0,
            }),
            cv: Condvar::new(),
            registry,
            store,
            limits: Mutex::new(limits),
            events: Mutex::new(None),
            workers_hint: AtomicU64::new(0),
        });
        let scheduler = Arc::new(Scheduler { inner });
        for i in 0..parallel {
            let inner = scheduler.inner.clone();
            std::thread::Builder::new()
                .name(format!("formatferry-worker-{i}"))
                .spawn(move || worker_loop(inner))
                .expect("failed to spawn worker thread");
        }
        scheduler.inner.workers_hint.store(parallel as u64, Ordering::SeqCst);
        scheduler
    }

    pub fn set_event_sink(&self, sink: EventSink) {
        if let Ok(mut guard) = self.inner.events.lock() {
            *guard = Some(sink);
        }
    }

    pub fn parallel(&self) -> usize {
        self.inner
            .limits
            .lock()
            .map(|l| l.max_parallel)
            .unwrap_or(1)
    }

    /// 入队并立即持久化。返回写入存储后的任务快照。
    pub fn submit(&self, mut job: Job) -> Job {
        job.state = JobState::Queued;
        job.updated_at = now_rfc3339();
        if let Err(e) = self.inner.store.upsert(&job) {
            tracing::error!("failed to persist queued job {}: {e}", job.id);
        }
        {
            let mut shared = self.inner.shared.lock().expect("queue mutex");
            shared.seq += 1;
            let seq = shared.seq;
            shared.pending.push((job.priority, seq, job.clone()));
        }
        self.inner.cv.notify_all();
        self.emit(&job);
        job
    }

    pub fn cancel(&self, id: &str) -> Result<bool, CoreError> {
        let mut shared = self.inner.shared.lock().expect("queue mutex");
        if let Some(flag) = shared.running.get(id) {
            flag.store(true, Ordering::SeqCst);
            return Ok(true);
        }
        if let Some(pos) = shared.pending.iter().position(|(_, _, j)| j.id == id) {
            let (_, _, mut job) = shared.pending.remove(pos);
            job.state = JobState::Cancelled;
            job.message = "cancelled before start".into();
            job.updated_at = now_rfc3339();
            self.inner.store.upsert(&job)?;
            self.emit(&job);
            return Ok(true);
        }
        Ok(false)
    }

    /// 失败/取消任务的重新尝试：生成新 id 的新任务，保留参数与输入。
    pub fn retry(&self, id: &str) -> Result<Option<Job>, CoreError> {
        let Some(old) = self.inner.store.get(id)? else {
            return Ok(None);
        };
        if !matches!(old.state, JobState::Failed | JobState::Cancelled) {
            return Err(CoreError::invalid(format!(
                "job {id} is {:?}, only failed/cancelled jobs can be retried",
                old.state
            )));
        }
        let mut job = Job {
            id: uuid::Uuid::new_v4().simple().to_string(),
            state: JobState::Queued,
            progress: 0,
            attempts: 0,
            message: String::new(),
            created_at: now_rfc3339(),
            updated_at: now_rfc3339(),
            started_at: None,
            finished_at: None,
            outputs: Vec::new(),
            error: None,
            logs: Vec::new(),
            ..old
        };
        job.updated_at = now_rfc3339();
        Ok(Some(self.submit(job)))
    }

    pub fn update_limits(&self, next: Limits) {
        if let Ok(mut guard) = self.inner.limits.lock() {
            let parallel = guard.max_parallel;
            *guard = next.clone();
            // 线程池在启动时创建，运行期只调整单任务上限；并发数变更需重启应用。
            let _ = parallel;
        }
    }

    pub fn limits(&self) -> Limits {
        self.inner
            .limits
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default()
    }

    /// 等待队列清空（测试与 CLI 使用）。
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            {
                let shared = self.inner.shared.lock().expect("queue mutex");
                if shared.pending.is_empty() && shared.active == 0 {
                    return true;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn shutdown(&self) {
        {
            let mut shared = self.inner.shared.lock().expect("queue mutex");
            shared.stop = true;
            for flag in shared.running.values() {
                flag.store(true, Ordering::SeqCst);
            }
        }
        self.inner.cv.notify_all();
    }

    /// 处理上次进程中断留下的 queued/running 记录（如实标注，不假装继续）。
    pub fn recover_stale(&self, reason: &str) -> Result<usize, CoreError> {
        let stale = self
            .inner
            .store
            .list(1000, Some(&[JobState::Queued, JobState::Running]))?;
        let mut count = 0;
        for mut job in stale {
            job.state = JobState::Failed;
            job.message = reason.to_string();
            job.error = Some(format!(
                "interrupted: the app was closed while this job was {:?}",
                job.state
            ));
            job.updated_at = now_rfc3339();
            job.finished_at = Some(now_rfc3339());
            self.inner.store.upsert(&job)?;
            self.emit(&job);
            count += 1;
        }
        Ok(count)
    }

    fn emit(&self, job: &Job) {
        if let Ok(guard) = self.inner.events.lock() {
            if let Some(sink) = guard.as_ref() {
                sink(job);
            }
        }
    }
}

fn take_next(inner: &Inner) -> Option<Job> {
    let mut shared = inner.shared.lock().expect("queue mutex");
    loop {
        if shared.stop {
            return None;
        }
        // 优先级高者优先，同优先级按提交顺序（seq 小者先）。
        let mut best: Option<usize> = None;
        for (idx, entry) in shared.pending.iter().enumerate() {
            best = match best {
                None => Some(idx),
                Some(b) => {
                    let (bprio, bseq, _) = &shared.pending[b];
                    if entry.0 > *bprio || (entry.0 == *bprio && entry.1 < *bseq) {
                        Some(idx)
                    } else {
                        Some(b)
                    }
                }
            };
        }
        if let Some(best) = best {
            let (_, _, job) = shared.pending.remove(best);
            shared.active += 1;
            let flag = Arc::new(AtomicBool::new(false));
            shared.running.insert(job.id.clone(), flag);
            return Some(job);
        }
        let (guard, timeout) = inner
            .cv
            .wait_timeout(shared, Duration::from_millis(500))
            .expect("queue mutex");
        shared = guard;
        if timeout.timed_out() {
            continue;
        }
    }
}

fn worker_loop(inner: Arc<Inner>) {
    loop {
        let Some(mut job) = take_next(&inner) else {
            return;
        };
        let cancel = {
            let shared = inner.shared.lock().expect("queue mutex");
            shared
                .running
                .get(&job.id)
                .cloned()
                .unwrap_or_else(|| Arc::new(AtomicBool::new(false)))
        };

        let limits = inner
            .limits
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default();

        let events = inner.events.lock().ok().and_then(|g| g.clone());
        let store = inner.store.clone();
        let template = job.clone();
        let last_emit = Mutex::new(Instant::now() - Duration::from_secs(1));

        let log = {
            let job_id = job.id.clone();
            Arc::new(move |line: &str| {
                tracing::info!(target: "formatferry.job", "{job_id}: {line}");
            })
        };

        let on_progress = {
            let events = events.clone();
            let store = store.clone();
            let snapshot = Arc::new(template.clone());
            Arc::new(move |pct: u8, msg: &str| {
                let throttle = last_emit
                    .lock()
                    .map(|t| t.elapsed() >= Duration::from_millis(200))
                    .unwrap_or(true);
                if !throttle {
                    return;
                }
                if let Ok(mut t) = last_emit.lock() {
                    *t = Instant::now();
                }
                let mut snap = (*snapshot).clone();
                snap.progress = pct;
                snap.message = msg.to_string();
                snap.updated_at = now_rfc3339();
                let _ = store.upsert(&snap);
                if let Some(sink) = events.as_ref() {
                    sink(&snap);
                }
            })
        };

        let mut opts = ExecuteOptions::new(limits, cancel, log);
        opts.on_progress = Some(on_progress);

        let state = execute(&inner.registry, &mut job, &opts);
        job.updated_at = now_rfc3339();
        if let Err(e) = store.upsert(&job) {
            tracing::error!("failed to persist job {}: {e}", job.id);
        }
        if let Some(sink) = events.as_ref() {
            sink(&job);
        }
        tracing::info!(
            target: "formatferry.job",
            "{} finished: {:?} ({} attempt(s))",
            job.id,
            state,
            job.attempts
        );

        {
            let mut shared = inner.shared.lock().expect("queue mutex");
            shared.running.remove(&job.id);
            shared.active = shared.active.saturating_sub(1);
        }
        inner.cv.notify_all();
    }
}
