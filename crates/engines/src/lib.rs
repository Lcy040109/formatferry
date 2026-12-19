#![allow(clippy::too_many_arguments)] // op()/encode_* 等声明式辅助函数参数天然较多
//! 内置转换引擎集合。
//!
//! 每个引擎只负责“把外部工具/库包装成可验证的转换”，所有安全与状态判断都在核心层。
//! 引擎必须如实探测依赖：缺工具时返回 `available=false`，绝不在运行时假装成功。

pub mod archive;
pub mod common;
pub mod document;
pub mod image;
pub mod media;
pub mod ocr;
pub mod pdf;

use formatferry_core::Registry;
use std::sync::Arc;

/// 全部内置引擎。新增引擎只需在此追加一行。
pub fn default_registry() -> Registry {
    Registry::new(vec![
        Arc::new(media::FfmpegEngine::new()),
        Arc::new(image::ImageMagickEngine::new()),
        Arc::new(pdf::LopdfEngine::new()),
        Arc::new(document::DocumentEngine::new()),
        Arc::new(archive::ArchiveEngine::new()),
        Arc::new(ocr::TesseractEngine::new()),
    ])
}

pub fn probe_json() -> serde_json::Value {
    default_registry().matrix()
}
