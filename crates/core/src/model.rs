//! 领域模型：任务、操作描述、参数、引擎探测结果。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

pub fn now_rfc3339() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
    /// 仅当引擎声明支持 `resumable` 时才可能进入；当前无引擎实现真正的断点续算。
    Paused,
}

impl JobState {
    pub fn as_str(&self) -> &'static str {
        match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Succeeded => "succeeded",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
            JobState::Paused => "paused",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            JobState::Succeeded | JobState::Failed | JobState::Cancelled
        )
    }
}

/// 资源与安全上限。默认值是保守的本地桌面/移动取值，服务端可覆盖。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Limits {
    pub max_input_bytes: u64,
    pub max_output_bytes: u64,
    pub timeout_secs: u64,
    pub max_parallel: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_input_bytes: 8 * 1024 * 1024 * 1024,
            max_output_bytes: 16 * 1024 * 1024 * 1024,
            timeout_secs: 60 * 60,
            max_parallel: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(2)
                .clamp(1, 4),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParamKind {
    Bool,
    Int { min: i64, max: i64 },
    Float { min: f64, max: f64 },
    Enum { choices: Vec<String> },
    Text { max_len: usize },
}

/// 参数描述。界面据此自动生成表单，无需硬编码每个操作。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ParamSpec {
    pub name: String,
    pub kind: ParamKind,
    pub required: bool,
    pub default: Value,
    pub label_zh: String,
    pub label_en: String,
    pub help_zh: Option<String>,
    pub help_en: Option<String>,
}

impl ParamSpec {
    pub fn int(
        name: &str,
        label_zh: &str,
        label_en: &str,
        default: i64,
        min: i64,
        max: i64,
    ) -> Self {
        ParamSpec {
            name: name.into(),
            kind: ParamKind::Int { min, max },
            required: false,
            default: Value::from(default),
            label_zh: label_zh.into(),
            label_en: label_en.into(),
            help_zh: None,
            help_en: None,
        }
    }

    pub fn text(name: &str, label_zh: &str, label_en: &str, default: &str, max_len: usize) -> Self {
        ParamSpec {
            name: name.into(),
            kind: ParamKind::Text { max_len },
            required: false,
            default: Value::from(default),
            label_zh: label_zh.into(),
            label_en: label_en.into(),
            help_zh: None,
            help_en: None,
        }
    }

    pub fn choice(
        name: &str,
        label_zh: &str,
        label_en: &str,
        default: &str,
        choices: &[&str],
    ) -> Self {
        ParamSpec {
            name: name.into(),
            kind: ParamKind::Enum {
                choices: choices.iter().map(|s| s.to_string()).collect(),
            },
            required: false,
            default: Value::from(default),
            label_zh: label_zh.into(),
            label_en: label_en.into(),
            help_zh: None,
            help_en: None,
        }
    }

    pub fn boolean(name: &str, label_zh: &str, label_en: &str, default: bool) -> Self {
        ParamSpec {
            name: name.into(),
            kind: ParamKind::Bool,
            required: false,
            default: Value::from(default),
            label_zh: label_zh.into(),
            label_en: label_en.into(),
            help_zh: None,
            help_en: None,
        }
    }

    pub fn with_help(mut self, zh: &str, en: &str) -> Self {
        self.help_zh = Some(zh.into());
        self.help_en = Some(en.into());
        self
    }
}

/// 一个可执行操作（转换能力）的完整描述。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OperationInfo {
    pub id: String,
    pub engine: String,
    pub category: Category,
    pub title_zh: String,
    pub title_en: String,
    pub input_min: usize,
    pub input_max: usize,
    pub input_exts: Vec<String>,
    pub output_ext: String,
    pub param_specs: Vec<ParamSpec>,
    /// 转换质量/排版限制的明确说明，界面必须展示。
    pub quality_note_zh: Option<String>,
    pub quality_note_en: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Video,
    Audio,
    Image,
    Pdf,
    Document,
    Ebook,
    Archive,
    Ocr,
}

impl Category {
    pub fn as_str(&self) -> &'static str {
        match self {
            Category::Video => "video",
            Category::Audio => "audio",
            Category::Image => "image",
            Category::Pdf => "pdf",
            Category::Document => "document",
            Category::Ebook => "ebook",
            Category::Archive => "archive",
            Category::Ocr => "ocr",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ToolProbe {
    pub name: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub ok: bool,
}

/// 引擎自检结果。`available=false` 时 `reason` 必须说明缺什么，禁止静默失败。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EngineProbe {
    pub engine: String,
    pub available: bool,
    pub version: Option<String>,
    pub tools: Vec<ToolProbe>,
    pub reason_zh: Option<String>,
    pub reason_en: Option<String>,
}

impl EngineProbe {
    pub fn available(tools: Vec<ToolProbe>) -> Self {
        EngineProbe {
            engine: String::new(),
            available: true,
            version: None,
            tools,
            reason_zh: None,
            reason_en: None,
        }
    }

    pub fn missing(name: &str, reason_zh: &str, reason_en: &str) -> Self {
        EngineProbe {
            engine: String::new(),
            available: false,
            version: None,
            tools: vec![ToolProbe {
                name: name.into(),
                path: None,
                version: None,
                ok: false,
            }],
            reason_zh: Some(reason_zh.into()),
            reason_en: Some(reason_en.into()),
        }
    }
}

/// 操作在当前设备上的实际可用性。
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Availability {
    /// 引擎与外部工具均就绪。
    Available,
    /// 已实现，但本机缺少外部工具。
    ToolMissing {
        tool: String,
        reason_zh: String,
        reason_en: String,
    },
    /// 架构已登记但尚未实现（必须如实展示，不得假装可用）。
    Planned { note_zh: String, note_en: String },
    /// 当前平台不具备条件（例如缺少系统服务）。
    PlatformUnsupported { note_zh: String, note_en: String },
}

impl Availability {
    pub fn is_available(&self) -> bool {
        matches!(self, Availability::Available)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Capability {
    pub operation: OperationInfo,
    pub availability: Availability,
}

/// 一次转换任务的持久化形态。`params` 保留原始 JSON，便于未来参数演进。
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Job {
    pub id: String,
    pub op: String,
    pub engine: String,
    pub inputs: Vec<PathBuf>,
    pub output_dir: PathBuf,
    pub params: Map<String, Value>,
    pub priority: i32,
    pub state: JobState,
    /// 0..=100，只由引擎真实进度回调更新；未知进度时为 0 且 `message` 说明。
    pub progress: u8,
    pub message: String,
    pub attempts: u32,
    pub created_at: String,
    pub updated_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub outputs: Vec<PathBuf>,
    pub error: Option<String>,
    pub logs: Vec<String>,
}

impl Job {
    pub fn new(
        op: &OperationInfo,
        inputs: Vec<PathBuf>,
        output_dir: PathBuf,
        params: Map<String, Value>,
        priority: i32,
    ) -> Self {
        let now = now_rfc3339();
        Job {
            id: uuid::Uuid::new_v4().simple().to_string(),
            op: op.id.clone(),
            engine: op.engine.clone(),
            inputs,
            output_dir,
            params,
            priority,
            state: JobState::Queued,
            progress: 0,
            message: String::new(),
            attempts: 0,
            created_at: now.clone(),
            updated_at: now,
            started_at: None,
            finished_at: None,
            outputs: Vec::new(),
            error: None,
            logs: Vec::new(),
        }
    }

    pub fn param_str(&self, key: &str) -> Option<String> {
        self.params.get(key).and_then(|v| match v {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        })
    }

    pub fn param_i64(&self, key: &str) -> Option<i64> {
        self.params.get(key).and_then(|v| v.as_i64())
    }

    pub fn param_f64(&self, key: &str) -> Option<f64> {
        self.params.get(key).and_then(|v| v.as_f64())
    }

    pub fn param_bool(&self, key: &str) -> Option<bool> {
        self.params.get(key).and_then(|v| v.as_bool())
    }
}

/// 输出文件命名：主名 + 操作后缀 + 时间戳，绝不覆盖用户原文件。
pub fn output_path(
    output_dir: &std::path::Path,
    input: &std::path::Path,
    suffix: &str,
    ext: &str,
) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let stem = sanitize_stem(&stem);
    let stamp = OffsetDateTime::now_utc()
        .format(&time::macros::format_description!(
            "[year][month][day]-[hour][minute][second]"
        ))
        .unwrap_or_else(|_| "00000000-000000".into());
    output_dir.join(format!("{stem}-{suffix}-{stamp}.{ext}"))
}

fn sanitize_stem(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    let out: String = trimmed.chars().take(80).collect();
    if out.is_empty() {
        "output".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_path_does_not_reuse_input_name() {
        let dir = std::path::Path::new("/tmp/out");
        let p = output_path(
            dir,
            std::path::Path::new("/tmp/a/report.final.pdf"),
            "compress",
            "pdf",
        );
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("report.final-compress-"));
        assert!(name.ends_with(".pdf"));
    }

    #[test]
    fn stem_is_sanitized() {
        let dir = std::path::Path::new("/tmp/out");
        let p = output_path(
            dir,
            std::path::Path::new("/tmp/..weird:name?.txt"),
            "x",
            "txt",
        );
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(!name.contains('?'));
        assert!(!name.contains(':'));
    }
}
