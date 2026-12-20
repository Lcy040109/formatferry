//! 浏览器内 WASM 纯 Rust 转换子集。
//!
//! 与桌面/移动端走文件系统路径的引擎不同，本 crate 全程在内存里用 `Vec<u8>` 进出，
//! 不依赖 `std::fs`、不调用子进程，因此可以编译到 `wasm32-unknown-unknown`，在浏览器内运行。
//!
//! 只覆盖纯 Rust 可完成的操作：ZIP / TAR.GZ 压缩解压、lopdf 的 PDF 结构类操作。
//! 需要 Ghostscript / Poppler / FFmpeg / ImageMagick / LibreOffice / OCR 的操作不在此子集内，
//! 前端会把它们回退到局域网或自托管后端。

mod archive;
mod page_spec;
mod pdf;

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct InputFile {
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct OutputFile {
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct WasmError(pub String);

impl WasmError {
    pub fn invalid(msg: impl Into<String>) -> Self {
        WasmError(msg.into())
    }
}

/// 浏览器内可在 WASM 中完成的操作 ID（与前端 `WasmBackend` 保持一致）。
pub fn supported_ops() -> &'static [&'static str] {
    &[
        "archive.compress",
        "archive.extract",
        "pdf.merge",
        "pdf.split",
        "pdf.extract_pages",
        "pdf.reorder",
        "pdf.rotate",
        "pdf.watermark",
        "pdf.decrypt",
        "pdf.encrypt",
    ]
}

pub fn is_supported(op: &str) -> bool {
    supported_ops().contains(&op)
}

/// 在内存里执行一个子集操作。
///
/// `inputs` 为原始字节，`params` 为字符串参数（与后端引擎的参数命名一致）。
/// 不在子集内的操作会返回 [`WasmError`]，由调用方回退到其它后端。
pub fn run(
    op: &str,
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    match op {
        "archive.compress" => archive::compress(inputs, params),
        "archive.extract" => archive::extract(inputs),
        "pdf.merge" => pdf::merge(inputs),
        "pdf.split" => pdf::split(inputs, params),
        "pdf.extract_pages" => pdf::extract_pages(inputs, params),
        "pdf.reorder" => pdf::reorder(inputs, params),
        "pdf.rotate" => pdf::rotate(inputs, params),
        "pdf.watermark" => pdf::watermark(inputs, params),
        "pdf.decrypt" => pdf::decrypt(inputs, params),
        "pdf.encrypt" => pdf::encrypt(inputs, params),
        other => Err(WasmError::invalid(format!(
            "op {other} is not in the WASM subset"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_ids_are_unique_and_known() {
        let ops = supported_ops();
        assert_eq!(
            ops.len(),
            ops.iter().collect::<std::collections::HashSet<_>>().len()
        );
        for op in ops {
            assert!(is_supported(op));
        }
        assert!(!is_supported("pdf.compress"));
        assert!(!is_supported("archive.compress7z"));
    }

    #[test]
    fn unsupported_op_errors() {
        let err = run("pdf.to_images", &[], &HashMap::new()).unwrap_err();
        assert!(err.to_string().contains("WASM subset"));
    }
}
