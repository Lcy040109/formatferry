//! 内存版压缩 / 解压（ZIP / TAR / TAR.GZ / 单文件 GZ）。
//!
//! 纯 Rust 实现：`zip`、`tar`、`flate2`，无外部命令、无文件系统。

use crate::{InputFile, OutputFile, WasmError};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

const MAX_ENTRIES: usize = 1000;
const MAX_TOTAL_UNCOMPRESSED: u64 = 512 * 1024 * 1024;

fn entry_name(name: &str) -> String {
    name.rsplit('/')
        .next()
        .and_then(|n| n.rsplit('\\').next())
        .map(|n| n.to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "file".into())
        .replace(['/', '\\'], "_")
}

pub fn compress(
    inputs: &[InputFile],
    params: &HashMap<String, String>,
) -> Result<Vec<OutputFile>, WasmError> {
    if inputs.is_empty() {
        return Err(WasmError::invalid("compress needs at least one file"));
    }
    let format = params
        .get("format")
        .map(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .unwrap_or("zip");

    match format {
        "zip" => {
            let mut buf = Vec::new();
            {
                let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
                let options = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(0o644);
                for input in inputs {
                    let name = entry_name(&input.name);
                    writer
                        .start_file(name, options)
                        .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
                    writer
                        .write_all(&input.data)
                        .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
                }
                writer
                    .finish()
                    .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
            }
            Ok(vec![OutputFile {
                name: "archive.zip".into(),
                data: buf,
            }])
        }
        "tar.gz" => {
            let mut gz_buf = Vec::new();
            {
                let encoder = flate2::write::GzEncoder::new(
                    Cursor::new(&mut gz_buf),
                    flate2::Compression::default(),
                );
                let mut builder = tar::Builder::new(encoder);
                for input in inputs {
                    let name = entry_name(&input.name);
                    let mut header = tar::Header::new_gnu();
                    header.set_size(input.data.len() as u64);
                    header.set_mode(0o644);
                    header.set_cksum();
                    builder
                        .append_data(&mut header, name, Cursor::new(&input.data))
                        .map_err(|e| WasmError::invalid(format!("tar.gz: {e}")))?;
                }
                builder
                    .finish()
                    .map_err(|e| WasmError::invalid(format!("tar.gz: {e}")))?;
                let encoder = builder
                    .into_inner()
                    .map_err(|e| WasmError::invalid(format!("tar.gz: {e}")))?;
                encoder
                    .finish()
                    .map_err(|e| WasmError::invalid(format!("tar.gz: {e}")))?;
            }
            Ok(vec![OutputFile {
                name: "archive.tar.gz".into(),
                data: gz_buf,
            }])
        }
        other => Err(WasmError::invalid(format!(
            "archive format {other} is not in the WASM subset (7z/RAR excluded)"
        ))),
    }
}

fn looks_zip(data: &[u8]) -> bool {
    data.len() >= 4 && &data[0..4] == b"PK\x03\x04"
}

fn looks_gzip(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b
}

fn looks_tar(data: &[u8]) -> bool {
    data.len() >= 262 && &data[257..262] == b"ustar"
}

fn guard_relative(name: &str) -> Result<String, WasmError> {
    let clean = name.replace('\\', "/");
    let mut parts = Vec::new();
    for part in clean.split('/') {
        match part {
            "" | "." => continue,
            ".." => return Err(WasmError::invalid(format!("archive entry escapes: {name}"))),
            _ => parts.push(part.to_string()),
        }
    }
    if parts.is_empty() {
        return Err(WasmError::invalid(format!("invalid archive entry: {name}")));
    }
    Ok(parts.join("/"))
}

pub fn extract(inputs: &[InputFile]) -> Result<Vec<OutputFile>, WasmError> {
    let input = inputs
        .first()
        .ok_or_else(|| WasmError::invalid("extract needs one archive"))?;
    let data = &input.data;

    if looks_gzip(data) {
        // 先尝试当 tar.gz；失败再按单文件 gz 解压。
        match unpack_tar(flate2::read::GzDecoder::new(Cursor::new(data))) {
            Ok(files) => return Ok(files),
            Err(_) => {
                let mut decoder = flate2::read::GzDecoder::new(Cursor::new(data));
                let mut out = Vec::new();
                decoder
                    .read_to_end(&mut out)
                    .map_err(|e| WasmError::invalid(format!("gzip: {e}")))?;
                let name = entry_name(&input.name).trim_end_matches(".gz").to_string();
                return Ok(vec![OutputFile { name, data: out }]);
            }
        }
    }

    if looks_zip(data) {
        let mut archive = zip::ZipArchive::new(Cursor::new(data))
            .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
        let total = archive.len();
        if total > MAX_ENTRIES {
            return Err(WasmError::invalid("zip has too many entries"));
        }
        let mut outputs = Vec::new();
        let mut total_size: u64 = 0;
        for i in 0..total {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
            let Some(rel) = entry.enclosed_name() else {
                return Err(WasmError::invalid("zip entry escapes target"));
            };
            let rel = guard_relative(&rel.to_string_lossy())?;
            if entry.is_dir() {
                continue;
            }
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| WasmError::invalid(format!("zip: {e}")))?;
            total_size = total_size.saturating_add(buf.len() as u64);
            if total_size > MAX_TOTAL_UNCOMPRESSED {
                return Err(WasmError::invalid("archive expands beyond limit"));
            }
            outputs.push(OutputFile {
                name: rel,
                data: buf,
            });
        }
        return Ok(outputs);
    }

    if looks_tar(data) {
        return unpack_tar(Cursor::new(data));
    }

    Err(WasmError::invalid(
        "unsupported archive type in WASM subset (RAR / 7Z excluded)",
    ))
}

fn unpack_tar<R: Read>(reader: R) -> Result<Vec<OutputFile>, WasmError> {
    let mut archive = tar::Archive::new(reader);
    let mut outputs = Vec::new();
    let mut total_size: u64 = 0;
    let entries = archive
        .entries()
        .map_err(|e| WasmError::invalid(format!("tar: {e}")))?;
    for (idx, entry) in entries.enumerate() {
        if idx >= MAX_ENTRIES {
            return Err(WasmError::invalid("tar has too many entries"));
        }
        let mut entry = entry.map_err(|e| WasmError::invalid(format!("tar: {e}")))?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(WasmError::invalid("tar contains links, refused for safety"));
        }
        let path = entry
            .path()
            .map_err(|e| WasmError::invalid(format!("tar: {e}")))?
            .to_string_lossy()
            .to_string();
        let rel = guard_relative(&path)?;
        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .map_err(|e| WasmError::invalid(format!("tar: {e}")))?;
        total_size = total_size.saturating_add(buf.len() as u64);
        if total_size > MAX_TOTAL_UNCOMPRESSED {
            return Err(WasmError::invalid("archive expands beyond limit"));
        }
        if !buf.is_empty() || entry.header().size().unwrap_or(0) > 0 {
            outputs.push(OutputFile {
                name: rel,
                data: buf,
            });
        }
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> Vec<InputFile> {
        vec![
            InputFile {
                name: "a.txt".into(),
                data: b"hello".to_vec(),
            },
            InputFile {
                name: "b.txt".into(),
                data: b"world".to_vec(),
            },
        ]
    }

    #[test]
    fn zip_roundtrip() {
        let params = HashMap::from([("format".into(), "zip".into())]);
        let out = compress(&inputs(), &params).unwrap();
        assert_eq!(out.len(), 1);
        let back = extract(&[InputFile {
            name: "archive.zip".into(),
            data: out[0].data.clone(),
        }])
        .unwrap();
        assert_eq!(back.len(), 2);
        let first = back.iter().find(|f| f.name == "a.txt").unwrap();
        assert_eq!(first.data, b"hello");
    }

    #[test]
    fn tar_gz_roundtrip() {
        let params = HashMap::from([("format".into(), "tar.gz".into())]);
        let out = compress(&inputs(), &params).unwrap();
        let back = extract(&[InputFile {
            name: "archive.tar.gz".into(),
            data: out[0].data.clone(),
        }])
        .unwrap();
        assert_eq!(back.len(), 2);
    }

    #[test]
    fn rejects_path_traversal() {
        let evil = [b"PK\x03\x04".as_slice(), &[0u8; 300]].concat();
        // 仅构造一个不完整的 zip；主要校验 guard_relative 规则。
        assert!(guard_relative("../escape.txt").is_err());
        assert!(guard_relative("a/../b.txt").is_err());
        assert!(guard_relative("ok/file.txt").is_ok());
        assert!(!evil.is_empty());
    }
}
