//! 安全守卫：文件类型指纹校验、路径穿越防护、压缩炸弹与嵌套炸弹检测。
//!
//! 原则：宁可拒绝并说明原因，也不把可疑文件送进转换器。所有拒绝都返回带明确
//! 原因的 [`CoreError::Guard`]，界面原样展示给用户。

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Pdf,
    Zip,
    Rar,
    SevenZ,
    Gzip,
    Tar,
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Tiff,
    Heif,
    Svg,
    Text,
    Mp4,
    Matroska,
    Avi,
    MpegTs,
    Mp3,
    Wav,
    Flac,
    Ogg,
    Ole,
    PeExecutable,
    Elf,
    MachO,
    Script,
    Wasm,
    Unknown,
}

impl FileKind {
    pub fn is_executable(&self) -> bool {
        matches!(
            self,
            FileKind::PeExecutable | FileKind::Elf | FileKind::MachO | FileKind::Script
        )
    }
    pub fn is_archive(&self) -> bool {
        matches!(
            self,
            FileKind::Zip | FileKind::Rar | FileKind::SevenZ | FileKind::Gzip | FileKind::Tar
        )
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            FileKind::Pdf => "pdf",
            FileKind::Zip => "zip",
            FileKind::Rar => "rar",
            FileKind::SevenZ => "7z",
            FileKind::Gzip => "gzip",
            FileKind::Tar => "tar",
            FileKind::Png => "png",
            FileKind::Jpeg => "jpeg",
            FileKind::Gif => "gif",
            FileKind::Webp => "webp",
            FileKind::Bmp => "bmp",
            FileKind::Tiff => "tiff",
            FileKind::Heif => "heif",
            FileKind::Svg => "svg",
            FileKind::Text => "text",
            FileKind::Mp4 => "mp4",
            FileKind::Matroska => "matroska",
            FileKind::Avi => "avi",
            FileKind::MpegTs => "mpeg-ts",
            FileKind::Mp3 => "mp3",
            FileKind::Wav => "wav",
            FileKind::Flac => "flac",
            FileKind::Ogg => "ogg",
            FileKind::Ole => "ole",
            FileKind::PeExecutable => "pe",
            FileKind::Elf => "elf",
            FileKind::MachO => "macho",
            FileKind::Script => "script",
            FileKind::Wasm => "wasm",
            FileKind::Unknown => "unknown",
        }
    }
}

pub fn sniff_bytes(head: &[u8]) -> FileKind {
    let starts = |sig: &[u8]| head.len() >= sig.len() && &head[..sig.len()] == sig;
    if starts(b"%PDF") {
        return FileKind::Pdf;
    }
    if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") {
        return FileKind::Zip;
    }
    if starts(b"Rar!\x1a\x07") {
        return FileKind::Rar;
    }
    if starts(b"7z\xbc\xaf\x27\x1c") {
        return FileKind::SevenZ;
    }
    if starts(&[0x1f, 0x8b]) {
        return FileKind::Gzip;
    }
    if head.len() > 262 && &head[257..262] == b"ustar" {
        return FileKind::Tar;
    }
    if starts(&[0x89, b'P', b'N', b'G']) {
        return FileKind::Png;
    }
    if starts(&[0xff, 0xd8, 0xff]) {
        return FileKind::Jpeg;
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return FileKind::Gif;
    }
    if head.len() > 12 && &head[0..4] == b"RIFF" {
        match &head[8..12] {
            b"WEBP" => return FileKind::Webp,
            b"AVI " => return FileKind::Avi,
            b"WAVE" => return FileKind::Wav,
            _ => {}
        }
    }
    if starts(b"BM") && head.len() > 14 {
        return FileKind::Bmp;
    }
    if starts(&[b'I', b'I', 0x2a, 0x00]) || starts(&[b'M', b'M', 0x00, 0x2a]) {
        return FileKind::Tiff;
    }
    if starts(b"OggS") {
        return FileKind::Ogg;
    }
    if starts(b"fLaC") {
        return FileKind::Flac;
    }
    if starts(b"ID3") || starts(&[0xff, 0xfb]) || starts(&[0xff, 0xf3]) {
        return FileKind::Mp3;
    }
    if head.len() > 12 && &head[4..8] == b"ftyp" {
        return FileKind::Heif;
    }
    if starts(&[0x1a, 0x45, 0xdf, 0xa3]) {
        return FileKind::Matroska;
    }
    if starts(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]) {
        return FileKind::Ole;
    }
    if starts(b"MZ") {
        return FileKind::PeExecutable;
    }
    if starts(b"\x7fELF") {
        return FileKind::Elf;
    }
    if starts(&[0xcf, 0xfa, 0xed, 0xfe])
        || starts(&[0xfe, 0xed, 0xfa, 0xcf])
        || starts(&[0xce, 0xfa, 0xed, 0xfe])
        || starts(&[0xfe, 0xed, 0xfa, 0xce])
    {
        return FileKind::MachO;
    }
    if starts(b"#!") {
        return FileKind::Script;
    }
    if starts(b"\0asm") {
        return FileKind::Wasm;
    }
    // MPEG-TS：通常是 0x47 同步字节按 188 字节重复。
    if head.len() > 377 && head[0] == 0x47 && head[188] == 0x47 && head[376] == 0x47 {
        return FileKind::MpegTs;
    }
    let text_head = &head[..head.len().min(512)];
    if let Ok(s) = std::str::from_utf8(text_head) {
        let trimmed = s.trim_start_matches('\u{feff}').trim_start();
        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("<svg") || (lower.starts_with("<?xml") && lower.contains("<svg")) {
            return FileKind::Svg;
        }
        if !trimmed.is_empty()
            && trimmed
                .chars()
                .all(|c| !c.is_control() || c == '\n' || c == '\r' || c == '\t')
        {
            return FileKind::Text;
        }
    }
    FileKind::Unknown
}

pub fn sniff_file(path: &Path) -> Result<FileKind, CoreError> {
    let mut f = File::open(path)?;
    let mut head = vec![0u8; 1024];
    let n = f.read(&mut head)?;
    head.truncate(n);
    Ok(sniff_bytes(&head))
}

/// 扩展名与指纹是否相容。返回 `Err` 表示“明显不符”，属于需要拦截的伪装文件。
pub fn compatible(ext: &str, kind: FileKind) -> bool {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    use FileKind::*;
    match ext.as_str() {
        "pdf" => matches!(kind, Pdf | Unknown),
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "epub" | "zip" => {
            matches!(kind, Zip | Unknown)
        }
        "doc" | "xls" | "ppt" | "rtf" => matches!(kind, Ole | Text | Unknown),
        "rar" => matches!(kind, Rar | Unknown),
        "7z" => matches!(kind, SevenZ | Unknown),
        "gz" => matches!(kind, Gzip | Unknown),
        "tar" => matches!(kind, Tar | Unknown),
        "png" => matches!(kind, Png | Unknown),
        "jpg" | "jpeg" => matches!(kind, Jpeg | Unknown),
        "gif" => matches!(kind, Gif | Unknown),
        "webp" => matches!(kind, Webp | Unknown),
        "bmp" => matches!(kind, Bmp | Unknown),
        "tif" | "tiff" => matches!(kind, Tiff | Unknown),
        "heic" | "heif" | "avif" | "m4a" | "mp4" | "mov" => {
            matches!(kind, Heif | Mp4 | Unknown)
        }
        "svg" => matches!(kind, Svg | Text | Unknown),
        "txt" | "md" | "csv" | "html" | "htm" | "fb2" | "json" | "xml" => {
            matches!(kind, Text | Unknown)
        }
        "mp3" => matches!(kind, Mp3 | Unknown),
        "wav" => matches!(kind, Wav | Unknown),
        "flac" => matches!(kind, Flac | Unknown),
        "ogg" | "opus" => matches!(kind, Ogg | Unknown),
        "aac" => matches!(kind, Mp3 | Unknown),
        "wma" => matches!(kind, Ole | Unknown),
        "mkv" | "webm" => matches!(kind, Matroska | Unknown),
        "avi" => matches!(kind, Avi | Unknown),
        "ts" => matches!(kind, MpegTs | Unknown),
        "wmv" | "flv" => matches!(kind, Ole | Matroska | Unknown),
        _ => true,
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct InputInfo {
    pub path: PathBuf,
    pub kind: FileKind,
    pub size: u64,
    pub ext: String,
}

/// 入口校验：存在性、普通文件、非符号链接、大小上限、指纹与扩展名相容、非可执行文件。
pub fn validate_input(path: &Path, max_bytes: u64) -> Result<InputInfo, CoreError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| CoreError::invalid(format!("cannot read {}: {e}", path.display())))?;
    if meta.file_type().is_symlink() {
        return Err(CoreError::guard(format!(
            "refused symbolic link input: {}",
            path.display()
        )));
    }
    if !meta.is_file() {
        return Err(CoreError::invalid(format!(
            "not a regular file: {}",
            path.display()
        )));
    }
    if meta.len() == 0 {
        return Err(CoreError::invalid(format!(
            "empty file: {}",
            path.display()
        )));
    }
    if meta.len() > max_bytes {
        return Err(CoreError::guard(format!(
            "file exceeds limit of {} bytes: {}",
            max_bytes,
            path.display()
        )));
    }
    let kind = sniff_file(path)?;
    if kind.is_executable() {
        return Err(CoreError::guard(format!(
            "refused executable or script input ({}): {}",
            kind.as_str(),
            path.display()
        )));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !ext.is_empty() && !compatible(&ext, kind) {
        return Err(CoreError::guard(format!(
            "file content ({}) does not match extension .{}: {}",
            kind.as_str(),
            ext,
            path.display()
        )));
    }
    Ok(InputInfo {
        path: path.to_path_buf(),
        kind,
        size: meta.len(),
        ext,
    })
}

/// 归一化路径并确保目标位于 `base` 之内。用于所有输出路径。
pub fn ensure_within(base: &Path, target: &Path) -> Result<PathBuf, CoreError> {
    if target.components().any(|c| c == Component::ParentDir) {
        return Err(CoreError::guard(format!(
            "path traversal rejected: {}",
            target.display()
        )));
    }
    std::fs::create_dir_all(base)?;
    let base_c = base.canonicalize()?;
    let parent = target
        .parent()
        .ok_or_else(|| CoreError::guard("output path has no parent"))?;
    std::fs::create_dir_all(parent)?;
    let parent_c = parent.canonicalize()?;
    if !parent_c.starts_with(&base_c) {
        return Err(CoreError::guard(format!(
            "output outside allowed directory: {}",
            target.display()
        )));
    }
    let name = target
        .file_name()
        .ok_or_else(|| CoreError::guard("output path has no file name"))?;
    Ok(parent_c.join(name))
}

#[derive(Serialize, Clone, Debug)]
pub struct ArchiveLimits {
    pub max_entries: usize,
    pub max_total_uncompressed: u64,
    pub max_ratio: u64,
    pub max_name_len: usize,
    pub max_nested_archives: usize,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        ArchiveLimits {
            max_entries: 20_000,
            max_total_uncompressed: 16 * 1024 * 1024 * 1024,
            max_ratio: 200,
            max_name_len: 512,
            max_nested_archives: 8,
        }
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ArchiveScan {
    pub entries: usize,
    pub total_uncompressed: u64,
    pub max_entry: u64,
    pub nested_archives: usize,
    pub warnings: Vec<String>,
}

/// ZIP 压缩炸弹/路径穿越扫描。仅在读取中央目录，不解压。
pub fn scan_zip(path: &Path, limits: &ArchiveLimits) -> Result<ArchiveScan, CoreError> {
    let file = File::open(path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| CoreError::guard(format!("invalid zip container: {e}")))?;
    let mut scan = ArchiveScan::default();
    let mut compressed_total: u64 = 0;

    for i in 0..archive.len() {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| CoreError::guard(format!("corrupt zip entry {i}: {e}")))?;
        scan.entries += 1;
        if scan.entries > limits.max_entries {
            return Err(CoreError::guard(format!(
                "archive has more than {} entries (possible bomb)",
                limits.max_entries
            )));
        }
        // zip 9 起 name() 返回 Result<Cow<str>, ZipError>：非法 UTF-8 名字必须当作可疑包拒绝
        let name = entry
            .name()
            .map_err(|e| CoreError::guard(format!("zip entry {i} has invalid name: {e}")))?
            .to_string();
        if name.len() > limits.max_name_len {
            return Err(CoreError::guard(format!(
                "archive entry name too long: {} chars",
                name.len()
            )));
        }
        if entry.enclosed_name().is_none() {
            return Err(CoreError::guard(format!(
                "archive entry escapes target directory: {name}"
            )));
        }
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(CoreError::guard(format!(
                    "archive contains symbolic link entry: {name}"
                )));
            }
        }
        let size = entry.size();
        scan.total_uncompressed = scan.total_uncompressed.saturating_add(size);
        scan.max_entry = scan.max_entry.max(size);
        compressed_total = compressed_total.saturating_add(entry.compressed_size());
        if scan.total_uncompressed > limits.max_total_uncompressed {
            return Err(CoreError::guard(format!(
                "archive expands beyond {} bytes",
                limits.max_total_uncompressed
            )));
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zip")
            || lower.ends_with(".7z")
            || lower.ends_with(".rar")
            || lower.ends_with(".tar")
            || lower.ends_with(".gz")
        {
            scan.nested_archives += 1;
        }
    }

    let ratio = if compressed_total == 0 {
        scan.total_uncompressed
    } else {
        scan.total_uncompressed / compressed_total.max(1)
    };
    if ratio > limits.max_ratio && scan.total_uncompressed > 64 * 1024 * 1024 {
        return Err(CoreError::guard(format!(
            "compression ratio {ratio}:1 exceeds limit (possible zip bomb)"
        )));
    }
    if scan.nested_archives > limits.max_nested_archives {
        return Err(CoreError::guard(format!(
            "too many nested archives: {}",
            scan.nested_archives
        )));
    }
    Ok(scan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn detects_pdf_and_png() {
        assert_eq!(sniff_bytes(b"%PDF-1.7\n..."), FileKind::Pdf);
        assert_eq!(sniff_bytes(&[0x89, b'P', b'N', b'G', 0x0d]), FileKind::Png);
    }

    #[test]
    fn detects_executable() {
        assert!(sniff_bytes(b"MZ\x90\x00").is_executable());
        assert!(sniff_bytes(b"\x7fELF\x02").is_executable());
        assert!(sniff_bytes(b"#!/bin/sh\n").is_executable());
    }

    #[test]
    fn detects_svg_before_text() {
        assert_eq!(sniff_bytes(b"<svg xmlns=\"...\">"), FileKind::Svg);
    }

    #[test]
    fn rejects_extension_mismatch() {
        assert!(!compatible("mp4", FileKind::Zip));
        assert!(compatible("docx", FileKind::Zip));
        assert!(compatible("mp4", FileKind::Heif));
    }

    #[test]
    fn ensure_within_blocks_escape() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("out");
        std::fs::create_dir_all(&base).unwrap();
        assert!(ensure_within(&base, &base.join("a.txt")).is_ok());
        assert!(ensure_within(&base, &base.join("../escape.txt")).is_err());
    }

    #[test]
    fn validate_input_rejects_symlink() {
        #[cfg(unix)]
        {
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("real.txt");
            std::fs::write(&target, b"hello").unwrap();
            let link = dir.path().join("link.txt");
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert!(validate_input(&link, 1024).is_err());
        }
    }

    #[test]
    fn zip_scan_flags_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("evil.zip");
        let f = File::create(&path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        w.start_file("../evil.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        let err = scan_zip(&path, &ArchiveLimits::default()).unwrap_err();
        assert!(format!("{err}").contains("escapes"));
    }
}
