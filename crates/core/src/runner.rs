//! 任务执行器：把“声称完成”变成“可验证的完成”。
//!
//! 只有同时满足以下条件，任务才会被标记为成功：
//! 1. 输入通过 [`crate::guard::validate_input`]；
//! 2. 引擎返回了至少一个产出文件；
//! 3. 每个产出都位于用户指定输出目录内、真实存在、大小 > 0 且未超过上限；
//! 4. 产出路径与任何输入文件不重叠（绝不覆盖用户原文件）。

use crate::error::{EngineError, EngineErrorKind};
use crate::guard;
use crate::model::{now_rfc3339, Job, JobState, Limits};
use crate::registry::{ExecContext, LogSink, ProgressSink, Registry};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub struct ExecuteOptions {
    pub limits: Limits,
    pub cancel: Arc<AtomicBool>,
    pub log: LogSink,
    /// 供服务端/界面实时转发；引擎每上报一次真实进度就会触发。
    pub on_progress: Option<ProgressSink>,
}

impl ExecuteOptions {
    pub fn new(limits: Limits, cancel: Arc<AtomicBool>, log: LogSink) -> Self {
        ExecuteOptions {
            limits,
            cancel,
            log,
            on_progress: None,
        }
    }
}

fn verify_outputs(
    outputs: Vec<PathBuf>,
    output_dir: &Path,
    inputs: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<PathBuf>, EngineError> {
    if outputs.is_empty() {
        return Err(EngineError::new(
            EngineErrorKind::InvalidOutput,
            "engine produced no output files",
        ));
    }
    let mut verified = Vec::new();
    for path in outputs {
        let secured = guard::ensure_within(output_dir, &path)
            .map_err(|e| EngineError::new(EngineErrorKind::InvalidOutput, e.to_string()))?;
        let meta = std::fs::metadata(&secured).map_err(|e| {
            EngineError::new(
                EngineErrorKind::InvalidOutput,
                format!("declared output missing: {} ({e})", secured.display()),
            )
        })?;
        if !meta.is_file() {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                format!("declared output is not a file: {}", secured.display()),
            ));
        }
        if meta.len() == 0 {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                format!("declared output is empty: {}", secured.display()),
            ));
        }
        if meta.len() > max_bytes {
            return Err(EngineError::new(
                EngineErrorKind::InvalidOutput,
                format!(
                    "output exceeds size limit ({} > {} bytes)",
                    meta.len(),
                    max_bytes
                ),
            ));
        }
        for input in inputs {
            if let (Ok(a), Ok(b)) = (input.canonicalize(), secured.canonicalize()) {
                if a == b {
                    return Err(EngineError::new(
                        EngineErrorKind::InvalidOutput,
                        "engine tried to overwrite an input file",
                    ));
                }
            }
        }
        verified.push(secured);
    }
    verified.sort();
    verified.dedup();
    Ok(verified)
}

/// 执行一个任务并原地更新其状态。返回最终状态。
pub fn execute(registry: &Registry, job: &mut Job, opts: &ExecuteOptions) -> JobState {
    job.state = JobState::Running;
    job.started_at = Some(now_rfc3339());
    job.updated_at = now_rfc3339();
    job.attempts += 1;
    job.error = None;
    job.progress = 0;
    job.message = "starting".into();
    job.outputs.clear();

    // 统一成绝对路径：引擎会把工作目录切到 .formatferry-work，相对路径会被解析错位。
    if let Ok(dir) = std::fs::create_dir_all(&job.output_dir)
        .and_then(|_| job.output_dir.canonicalize())
    {
        job.output_dir = dir;
    }
    job.inputs = job
        .inputs
        .iter()
        .map(|p| p.canonicalize().unwrap_or_else(|_| p.clone()))
        .collect();

    let result = run_inner(registry, job, opts);

    job.finished_at = Some(now_rfc3339());
    job.updated_at = now_rfc3339();
    match result {
        Ok(outputs) => {
            job.outputs = outputs;
            job.state = JobState::Succeeded;
            job.progress = 100;
            job.message = "completed".into();
        }
        Err(e) => {
            let state = if e.kind == EngineErrorKind::Cancelled {
                JobState::Cancelled
            } else {
                JobState::Failed
            };
            if state == JobState::Cancelled {
                job.message = "cancelled".into();
            } else {
                job.message = e.message.clone();
            }
            let mut detail = format!("{:?}: {}", e.kind, e.message);
            if let Some(cmd) = &e.command {
                detail.push_str(&format!("\ncommand: {cmd}"));
            }
            if let Some(tail) = &e.stderr_tail {
                detail.push_str(&format!("\nstderr:\n{tail}"));
            }
            job.error = Some(detail.clone());
            job.logs.push(detail);
            job.state = state;
        }
    }
    let _ = std::fs::remove_dir_all(Registry::work_root(&job.output_dir).join(&job.id));
    job.state
}

fn run_inner(
    registry: &Registry,
    job: &mut Job,
    opts: &ExecuteOptions,
) -> Result<Vec<PathBuf>, EngineError> {
    let op = registry.operation(&job.op).ok_or_else(|| {
        EngineError::unsupported(format!("unknown operation id: {}", job.op))
    })?;
    match registry.availability(&job.op) {
        Some(a) if a.is_available() => {}
        Some(other) => {
            return Err(EngineError::unsupported(format!(
                "operation {} is not available on this device: {:?}",
                job.op, other
            )))
        }
        None => return Err(EngineError::unsupported("unknown operation")),
    }

    if job.inputs.len() < op.input_min {
        return Err(EngineError::invalid_input(format!(
            "{} needs at least {} input file(s)",
            op.id, op.input_min
        )));
    }
    if job.inputs.len() > op.input_max {
        return Err(EngineError::invalid_input(format!(
            "{} accepts at most {} input file(s)",
            op.id, op.input_max
        )));
    }

    for input in &job.inputs {
        let info = guard::validate_input(input, opts.limits.max_input_bytes)
            .map_err(|e| EngineError::invalid_input(e.to_string()))?;
        if !op.input_exts.is_empty() {
            let ext_ok = op
                .input_exts
                .iter()
                .any(|e| e == &info.ext || e == "*");
            if !ext_ok {
                return Err(EngineError::invalid_input(format!(
                    "{} does not accept .{} input (accepted: {})",
                    op.id,
                    info.ext,
                    op.input_exts.join(", ")
                )));
            }
        }
        // 压缩包在解压前先做炸弹/穿越扫描。
        if info.kind.is_archive() && info.kind == guard::FileKind::Zip {
            let scan = guard::scan_zip(input, &guard::ArchiveLimits::default())
                .map_err(|e| EngineError::invalid_input(e.to_string()))?;
            (opts.log)(&format!(
                "archive scan: {} entries, {} bytes uncompressed",
                scan.entries, scan.total_uncompressed
            ));
        }
    }

    let engine = registry
        .engine_of(&job.op)
        .ok_or_else(|| EngineError::unsupported("engine not registered"))?;

    let work_dir = Registry::work_root(&job.output_dir).join(&job.id);
    std::fs::create_dir_all(&work_dir)?;

    let progress_state = Arc::new(Mutex::new((0u8, String::new())));
    let p_state = progress_state.clone();
    let external = opts.on_progress.clone();
    let progress: ProgressSink = Arc::new(move |pct, msg| {
        if let Ok(mut guard) = p_state.lock() {
            guard.0 = pct;
            guard.1 = msg.to_string();
        }
        if let Some(cb) = external.as_ref() {
            cb(pct, msg);
        }
    });

    let ctx = ExecContext {
        job_id: job.id.clone(),
        output_dir: job.output_dir.clone(),
        work_dir: work_dir.clone(),
        cancel: opts.cancel.clone(),
        progress: progress.clone(),
        log: opts.log.clone(),
        limits: opts.limits.clone(),
    };

    (opts.log)(&format!("engine={} op={}", engine.id(), job.op));
    let outputs = engine.run(&ctx, job)?;

    if let Ok(guard) = progress_state.lock() {
        job.progress = guard.0;
        if !guard.1.is_empty() {
            job.message = guard.1.clone();
        }
    }

    let verified = verify_outputs(
        outputs,
        &job.output_dir,
        &job.inputs,
        opts.limits.max_output_bytes,
    );
    // 引擎没有分阶段上报进度时，这里只补一条“确实完成了”的 100%，
    // 时间点就是产物校验通过之后，不存在预估或虚假进度。
    let _ = &progress;
    if verified.is_ok() {
        if let Some(cb) = opts.on_progress.as_ref() {
            cb(100, "completed");
        }
    }
    verified
}
