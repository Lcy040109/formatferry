//! 引擎契约与能力矩阵。
//!
//! 新增格式 = 实现 `Engine` + 在 `formatferry_engines::default_registry` 注册，
//! 核心层、服务层、界面层都不需要改动。

use crate::error::EngineError;
use crate::model::{Availability, Capability, EngineProbe, Job, Limits, OperationInfo, ToolProbe};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub type ProgressSink = Arc<dyn Fn(u8, &str) + Send + Sync>;
pub type LogSink = Arc<dyn Fn(&str) + Send + Sync>;

/// 引擎运行时上下文。引擎只能通过它读写工作目录、上报进度、检查取消。
pub struct ExecContext {
    pub job_id: String,
    pub output_dir: PathBuf,
    pub work_dir: PathBuf,
    pub cancel: Arc<AtomicBool>,
    pub progress: ProgressSink,
    pub log: LogSink,
    pub limits: Limits,
}

impl ExecContext {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// 上报真实进度。百分比只能来自引擎实际观察到的数据（行数、帧时间、文件计数）。
    pub fn report(&self, pct: u8, message: impl Into<String>) {
        (self.progress)(pct.min(100), &message.into());
    }

    pub fn note(&self, message: impl AsRef<str>) {
        (self.log)(message.as_ref());
    }

    pub fn check_cancel(&self) -> Result<(), EngineError> {
        if self.cancelled() {
            Err(EngineError::cancelled())
        } else {
            Ok(())
        }
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.limits.timeout_secs)
    }

    pub fn work_path(&self, name: &str) -> PathBuf {
        self.work_dir.join(name)
    }
}

/// 已规划但尚未实现的转换（必须如实暴露给界面，不允许静默隐藏）。
pub struct PlannedOp {
    pub info: OperationInfo,
    pub note_zh: String,
    pub note_en: String,
}

pub trait Engine: Send + Sync {
    fn id(&self) -> &'static str;
    /// 探测本机外部依赖。每次构造 Registry 时调用一次。
    fn probe(&self) -> EngineProbe;
    /// 已真实实现、可执行的操作。
    fn operations(&self) -> Vec<OperationInfo>;
    /// 已知但未实现的操作。
    fn planned(&self) -> Vec<PlannedOp> {
        Vec::new()
    }
    /// 个别操作可能因缺少某个可选工具而不可用，覆盖引擎级结论。
    fn availability(&self, _op_id: &str) -> Option<Availability> {
        None
    }
    /// 是否支持断点续算。当前架构保留接口，但内置引擎均为 false。
    fn resumable(&self) -> bool {
        false
    }
    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError>;
}

struct Entry {
    info: OperationInfo,
    engine: Arc<dyn Engine>,
    availability: Availability,
}

pub struct Registry {
    engines: Vec<Arc<dyn Engine>>,
    probes: HashMap<String, EngineProbe>,
    entries: HashMap<String, Entry>,
    order: Vec<String>,
}

impl Registry {
    pub fn new(engines: Vec<Arc<dyn Engine>>) -> Self {
        let mut probes = HashMap::new();
        let mut entries = HashMap::new();
        let mut order = Vec::new();

        for engine in &engines {
            let mut probe = engine.probe();
            probe.engine = engine.id().to_string();
            probes.insert(engine.id().to_string(), probe.clone());

            for info in engine.operations() {
                let availability = engine.availability(&info.id).unwrap_or_else(|| {
                    if probe.available {
                        Availability::Available
                    } else {
                        let tool = probe
                            .tools
                            .iter()
                            .find(|t: &&ToolProbe| !t.ok)
                            .map(|t| t.name.clone())
                            .unwrap_or_else(|| engine.id().to_string());
                        Availability::ToolMissing {
                            tool,
                            reason_zh: probe
                                .reason_zh
                                .clone()
                                .unwrap_or_else(|| "本机缺少该引擎所需的外部工具".into()),
                            reason_en: probe
                                .reason_en
                                .clone()
                                .unwrap_or_else(|| "required external tool is missing".into()),
                        }
                    }
                });
                order.push(info.id.clone());
                entries.insert(
                    info.id.clone(),
                    Entry {
                        info,
                        engine: engine.clone(),
                        availability,
                    },
                );
            }

            for planned in engine.planned() {
                let availability = Availability::Planned {
                    note_zh: planned.note_zh,
                    note_en: planned.note_en,
                };
                order.push(planned.info.id.clone());
                entries.insert(
                    planned.info.id.clone(),
                    Entry {
                        info: planned.info,
                        engine: engine.clone(),
                        availability,
                    },
                );
            }
        }

        Registry {
            engines,
            probes,
            entries,
            order,
        }
    }

    pub fn engines(&self) -> &[Arc<dyn Engine>] {
        &self.engines
    }

    pub fn probes(&self) -> &HashMap<String, EngineProbe> {
        &self.probes
    }

    pub fn operation_ids(&self) -> &[String] {
        &self.order
    }

    pub fn operation(&self, id: &str) -> Option<&OperationInfo> {
        self.entries.get(id).map(|e| &e.info)
    }

    pub fn availability(&self, id: &str) -> Option<Availability> {
        self.entries.get(id).map(|e| e.availability.clone())
    }

    pub fn capabilities(&self) -> Vec<Capability> {
        self.order
            .iter()
            .filter_map(|id| self.entries.get(id))
            .map(|e| Capability {
                operation: e.info.clone(),
                availability: e.availability.clone(),
            })
            .collect()
    }

    pub fn available_capabilities(&self) -> Vec<Capability> {
        self.capabilities()
            .into_iter()
            .filter(|c| c.availability.is_available())
            .collect()
    }

    pub fn engine_of(&self, op_id: &str) -> Option<Arc<dyn Engine>> {
        self.entries.get(op_id).map(|e| e.engine.clone())
    }

    /// 能力矩阵快照（供 `/api/v1/capabilities` 与 CLI `probe` 输出）。
    pub fn matrix(&self) -> serde_json::Value {
        let engines: Vec<serde_json::Value> = self
            .engines
            .iter()
            .map(|e| {
                let probe = self.probes.get(e.id());
                serde_json::json!({
                    "id": e.id(),
                    "available": probe.map(|p| p.available).unwrap_or(false),
                    "version": probe.and_then(|p| p.version.clone()),
                    "tools": probe.map(|p| p.tools.clone()).unwrap_or_default(),
                    "reason_zh": probe.and_then(|p| p.reason_zh.clone()),
                    "reason_en": probe.and_then(|p| p.reason_en.clone()),
                    "resumable": e.resumable(),
                })
            })
            .collect();
        let capabilities = self.capabilities();
        let available = capabilities
            .iter()
            .filter(|c| c.availability.is_available())
            .count();
        serde_json::json!({
            "app": crate::APP_NAME,
            "version": crate::VERSION,
            "platform": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "engines": engines,
            "counts": {
                "operations": capabilities.len(),
                "available": available,
                "unavailable": capabilities.len() - available,
            },
            "capabilities": capabilities,
        })
    }

    /// 跨操作查询：给定输入扩展名可转到哪些扩展名（仅统计可用操作）。
    pub fn outputs_for(&self, input_ext: &str) -> Vec<String> {
        let ext = input_ext.trim_start_matches('.').to_ascii_lowercase();
        let mut out: Vec<String> = self
            .available_capabilities()
            .into_iter()
            .filter(|c| c.operation.input_exts.iter().any(|e| e == &ext))
            .map(|c| c.operation.output_ext)
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn work_root(output_dir: &Path) -> PathBuf {
        output_dir.join(".formatferry-work")
    }
}

impl Registry {
    /// 用默认参数补齐后构造任务；CLI、HTTP 服务、Flutter 桥接共用这一条路径，
    /// 保证界面/接口能提交的东西和真实引擎能力完全一致。
    pub fn new_job(
        &self,
        op: &str,
        inputs: Vec<std::path::PathBuf>,
        output_dir: std::path::PathBuf,
        params: &serde_json::Map<String, serde_json::Value>,
        priority: i32,
    ) -> Result<crate::model::Job, crate::error::CoreError> {
        let info = self
            .operation(op)
            .ok_or_else(|| crate::error::CoreError::Invalid(format!("unknown operation: {op}")))?
            .clone();
        let mut map = serde_json::Map::new();
        for spec in &info.param_specs {
            map.insert(spec.name.clone(), spec.default.clone());
        }
        for (k, v) in params {
            if !info.param_specs.iter().any(|s| &s.name == k) {
                return Err(crate::error::CoreError::Invalid(format!(
                    "operation {op} has no parameter `{k}`"
                )));
            }
            map.insert(k.clone(), v.clone());
        }
        Ok(crate::model::Job::new(
            &info, inputs, output_dir, map, priority,
        ))
    }
}
