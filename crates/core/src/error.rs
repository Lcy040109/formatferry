//! 错误类型。引擎错误携带机器可读的 `kind`，界面据此给出可操作的提示。

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("db: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("guard: {0}")]
    Guard(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid: {0}")]
    Invalid(String),
}

impl CoreError {
    pub fn guard(msg: impl Into<String>) -> Self {
        CoreError::Guard(msg.into())
    }
    pub fn invalid(msg: impl Into<String>) -> Self {
        CoreError::Invalid(msg.into())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineErrorKind {
    /// 本机缺少该引擎所需的外部工具。
    ToolMissing,
    /// 输入文件不合法（类型不符、被守卫拦截、损坏）。
    InvalidInput,
    /// 该操作不支持当前输入/参数组合。
    Unsupported,
    /// 外部工具返回非零退出码。
    ToolFailed,
    /// 超时被终止。
    Timeout,
    /// 用户取消。
    Cancelled,
    /// 输出校验失败（不存在、为空、越界）。
    InvalidOutput,
    /// 内部错误。
    Internal,
}

#[derive(Debug, thiserror::Error)]
#[error("{kind:?}: {message}")]
pub struct EngineError {
    pub kind: EngineErrorKind,
    pub message: String,
    /// 供日志/报告展示的外部命令（已脱敏，不含用户密钥）。
    pub command: Option<String>,
    pub stderr_tail: Option<String>,
}

impl EngineError {
    pub fn new(kind: EngineErrorKind, message: impl Into<String>) -> Self {
        EngineError {
            kind,
            message: message.into(),
            command: None,
            stderr_tail: None,
        }
    }
    pub fn tool_missing(tool: &str) -> Self {
        Self::new(
            EngineErrorKind::ToolMissing,
            format!("required tool not found on this device: {tool}"),
        )
    }
    pub fn invalid_input(msg: impl Into<String>) -> Self {
        Self::new(EngineErrorKind::InvalidInput, msg)
    }
    pub fn unsupported(msg: impl Into<String>) -> Self {
        Self::new(EngineErrorKind::Unsupported, msg)
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(EngineErrorKind::Internal, msg)
    }
    pub fn cancelled() -> Self {
        Self::new(EngineErrorKind::Cancelled, "cancelled by user")
    }
    pub fn with_command(mut self, cmd: impl Into<String>) -> Self {
        self.command = Some(cmd.into());
        self
    }
    pub fn with_stderr(mut self, stderr: impl Into<String>) -> Self {
        self.stderr_tail = Some(stderr.into());
        self
    }
}

impl From<std::io::Error> for EngineError {
    fn from(e: std::io::Error) -> Self {
        EngineError::new(EngineErrorKind::Internal, e.to_string())
    }
}
