//! FormatFerry core: 与界面无关的领域模型、能力矩阵、引擎契约、安全防护、存储与队列。
//!
//! 设计约束：
//! * 只依赖标准库与少量同步 crate，不绑定任何 GUI/网络框架，便于桌面、移动（FFI）、服务端复用。
//! * 引擎是插件：新增格式只实现 `Engine` trait 并注册，不改核心。
//! * 所有“转换成功”的判定都来自真实产出文件校验，见 [`runner`]。

pub mod error;
pub mod guard;
pub mod model;
pub mod queue;
pub mod registry;
pub mod runner;
pub mod store;
pub mod util;

pub use error::{CoreError, EngineError, EngineErrorKind};
pub use model::*;
pub use registry::{Engine, ExecContext, LogSink, ProgressSink, Registry};
pub use runner::ExecuteOptions;
pub use store::Store;

pub const APP_NAME: &str = "FormatFerry";
pub const APP_ID: &str = "app.formatferry";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
