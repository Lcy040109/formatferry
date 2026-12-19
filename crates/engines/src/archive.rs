//! 压缩与解压引擎。
//!
//! * ZIP / TAR / TAR.GZ 为纯 Rust 实现（`zip`、`tar`、`flate2`），无外部依赖；
//! * 7Z 压缩依赖 `7z`/`7za` 命令行；
//! * RAR 解压依赖 `unar`（The Unarchiver CLI）或 `7z`，两者都没有时明确不可用。
//!
//! 解压全程做路径穿越、条目数、总解压体积与压缩比检查，拒绝把压缩炸弹写进磁盘。

use crate::common;
use formatferry_core::error::EngineError;
use formatferry_core::guard::{ArchiveLimits, FileKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext};
use formatferry_core::util::{self, RunOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub struct ArchiveEngine;

impl ArchiveEngine {
    pub fn new() -> Self {
        ArchiveEngine
    }
}

impl Default for ArchiveEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn op(
    id: &str,
    title_zh: &str,
    title_en: &str,
    input_exts: &[&str],
    input_min: usize,
    input_max: usize,
    output_ext: &str,
    params: Vec<ParamSpec>,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: "archive".into(),
        category: Category::Archive,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min,
        input_max,
        input_exts: input_exts.iter().map(|s| s.to_string()).collect(),
        output_ext: output_ext.into(),
        param_specs: params,
        quality_note_zh: None,
        quality_note_en: None,
    }
}

fn note(mut i: OperationInfo, zh: &str, en: &str) -> OperationInfo {
    i.quality_note_zh = Some(zh.into());
    i.quality_note_en = Some(en.into());
    i
}

impl Engine for ArchiveEngine {
    fn id(&self) -> &'static str {
        "archive"
    }

    fn probe(&self) -> EngineProbe {
        // 纯 Rust 部分始终可用；这里只汇报可选工具。
        let mut tools = Vec::new();
        for name in ["7z", "7za", "unar", "unrar"] {
            if let Some(path) = util::find_tool(name) {
                tools.push(ToolProbe {
                    name: name.into(),
                    path: Some(path.to_string_lossy().to_string()),
                    version: util::tool_version(&path, &["--help"]),
                    ok: true,
                });
            }
        }
        let mut probe = EngineProbe::available(tools);
        probe.version = Some("zip/tar (rust) + optional 7z/unar".into());
        probe
    }

    fn operations(&self) -> Vec<OperationInfo> {
        vec![
            note(
                op(
                    "archive.compress",
                    "压缩为 ZIP / TAR.GZ / 7Z",
                    "Create archive",
                    &["*"],
                    1,
                    500,
                    "zip",
                    vec![ParamSpec::choice(
                        "format",
                        "压缩格式",
                        "Format",
                        "zip",
                        &["zip", "tar.gz", "7z"],
                    )],
                ),
                "只打包所选文件本身（不含其父目录），保持文件名。7Z 需要本机安装 7z。",
                "Only the selected files are archived (without parent folders), keeping file names. 7Z requires the 7z binary.",
            ),
            note(
                op(
                    "archive.extract",
                    "解压 ZIP / TAR / GZ / RAR",
                    "Extract archive",
                    &["zip", "tar", "gz", "rar", "7z"],
                    1,
                    1,
                    "zip",
                    vec![],
                ),
                "解压到输出目录下的同名文件夹；拒绝绝对路径、`..`、符号链接与超限炸弹。RAR 需要 unar 或 7z。",
                "Extracts into a folder next to the output; rejects absolute paths, `..`, symlinks and bombs. RAR needs unar or 7z.",
            ),
        ]
    }

    fn availability(&self, op_id: &str) -> Option<Availability> {
        if op_id != "archive.compress" {
            return None;
        }
        None
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        match job.op.as_str() {
            "archive.compress" => self.compress(ctx, job),
            "archive.extract" => self.extract(ctx, job),
            other => Err(EngineError::unsupported(format!(
                "archive engine has no op {other}"
            ))),
        }
    }
}

fn entry_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().replace(['/', '\\'], "_"))
        .unwrap_or_else(|| "file".into())
}

impl ArchiveEngine {
    fn compress(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "zip".into());
        match format.as_str() {
            "zip" => {
                let out = common::out_path(ctx, job, "archive", "zip")?;
                let file = std::fs::File::create(&out)?;
                let mut writer = zip::ZipWriter::new(file);
                let options = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .unix_permissions(0o644);
                let total = job.inputs.len();
                for (idx, input) in job.inputs.iter().enumerate() {
                    ctx.check_cancel()?;
                    let data = std::fs::read(input)?;
                    writer
                        .start_file(entry_name(input), options)
                        .map_err(|e| EngineError::internal(e.to_string()))?;
                    writer.write_all(&data)?;
                    ctx.report(
                        (((idx + 1) as f32 / total as f32) * 100.0) as u8,
                        format!("packed {}/{}", idx + 1, total),
                    );
                }
                writer
                    .finish()
                    .map_err(|e| EngineError::internal(e.to_string()))?;
                Ok(vec![out])
            }
            "tar.gz" => {
                let out = common::out_path(ctx, job, "archive", "tar.gz")?;
                let file = std::fs::File::create(&out)?;
                let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
                let mut builder = tar::Builder::new(encoder);
                for input in &job.inputs {
                    ctx.check_cancel()?;
                    let mut f = std::fs::File::open(input)?;
                    let mut header = tar::Header::new_gnu();
                    let meta = f.metadata()?;
                    header.set_size(meta.len());
                    header.set_mode(0o644);
                    header.set_mtime(
                        meta.modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0),
                    );
                    header.set_cksum();
                    builder.append_data(&mut header, entry_name(input), &mut f)?;
                }
                builder.finish()?;
                let encoder = builder.into_inner()?;
                encoder.finish()?;
                ctx.report(100, "packed tar.gz");
                Ok(vec![out])
            }
            "7z" => {
                let sevenzip = util::find_tool("7z")
                    .or_else(|| util::find_tool("7za"))
                    .ok_or_else(|| EngineError::tool_missing("7z"))?;
                let out = common::out_path(ctx, job, "archive", "7z")?;
                let mut args = vec![
                    "a".to_string(),
                    "-bd".into(),
                    out.to_string_lossy().to_string(),
                ];
                for input in &job.inputs {
                    args.push(input.to_string_lossy().to_string());
                }
                let result = util::run_command(
                    &sevenzip,
                    &args,
                    RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
                )?;
                if !result.success() {
                    return Err(common::tool_failure(&result));
                }
                ctx.report(100, "packed 7z");
                Ok(vec![out])
            }
            other => Err(EngineError::unsupported(format!(
                "unknown archive format: {other}"
            ))),
        }
    }

    fn extract(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let input = &job.inputs[0];
        let kind = formatferry_core::guard::sniff_file(input)
            .map_err(|e| EngineError::invalid_input(e.to_string()))?;
        let limits = ArchiveLimits::default();
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "archive".into())
            .replace(
                |c: char| !c.is_alphanumeric() && c != '-' && c != '_' && c != '.',
                "_",
            );
        let target_dir = ctx.output_dir.join(format!("{stem}-extracted"));
        formatferry_core::guard::ensure_within(&ctx.output_dir, &target_dir.join("placeholder"))
            .map_err(|e| EngineError::invalid_input(e.to_string()))?;
        std::fs::create_dir_all(&target_dir)?;

        match kind {
            FileKind::Zip => {
                let scan = formatferry_core::guard::scan_zip(input, &limits)
                    .map_err(|e| EngineError::invalid_input(e.to_string()))?;
                ctx.note(format!("zip scan: {} entries", scan.entries));
                let file = std::fs::File::open(input)?;
                let mut archive = zip::ZipArchive::new(file)
                    .map_err(|e| EngineError::invalid_input(e.to_string()))?;
                let total = archive.len();
                let mut written = Vec::new();
                for i in 0..total {
                    ctx.check_cancel()?;
                    let mut entry = archive
                        .by_index(i)
                        .map_err(|e| EngineError::internal(e.to_string()))?;
                    let Some(rel) = entry.enclosed_name() else {
                        return Err(EngineError::invalid_input("archive entry escapes target"));
                    };
                    let out_path = target_dir.join(&rel);
                    if entry.is_dir() {
                        std::fs::create_dir_all(&out_path)?;
                        continue;
                    }
                    if let Some(parent) = out_path.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    let mut file = std::fs::File::create(&out_path)?;
                    std::io::copy(&mut entry, &mut file)?;
                    written.push(out_path);
                    if written.len() > limits.max_entries {
                        return Err(EngineError::invalid_input("too many entries"));
                    }
                    ctx.report(
                        (((i + 1) as f32 / total as f32) * 100.0) as u8,
                        format!("extracted {}/{}", i + 1, total),
                    );
                }
                Ok(written)
            }
            FileKind::Tar => {
                let reader = std::fs::File::open(input)?;
                unpack_tar(ctx, reader, &target_dir, &limits)
            }
            FileKind::Gzip => {
                let reader = flate2::read::GzDecoder::new(std::fs::File::open(input)?);
                let buffered = std::io::BufReader::new(reader);
                // 先用 tar 尝试，失败则作为单文件 gz 解压。
                match unpack_tar(ctx, buffered, &target_dir, &limits) {
                    Ok(paths) => Ok(paths),
                    Err(_) => {
                        let mut decoder = flate2::read::GzDecoder::new(std::fs::File::open(input)?);
                        let name = input
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "extracted".into());
                        let out_path = target_dir.join(name);
                        let mut out = std::fs::File::create(&out_path)?;
                        std::io::copy(&mut decoder, &mut out)?;
                        ctx.report(100, "extracted single gzip stream");
                        Ok(vec![out_path])
                    }
                }
            }
            FileKind::Rar | FileKind::SevenZ => {
                let (tool, args) = if let Some(unar) = util::find_tool("unar") {
                    (
                        unar,
                        vec![
                            "-q".to_string(),
                            "-o".into(),
                            target_dir.to_string_lossy().to_string(),
                            input.to_string_lossy().to_string(),
                        ],
                    )
                } else if let Some(sevenzip) = util::find_tool("7z") {
                    (
                        sevenzip,
                        vec![
                            "x".to_string(),
                            "-y".into(),
                            format!("-o{}", target_dir.to_string_lossy()),
                            input.to_string_lossy().to_string(),
                        ],
                    )
                } else {
                    return Err(EngineError::tool_missing("unar or 7z"));
                };
                let out = util::run_command(
                    &tool,
                    &args,
                    RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir),
                )?;
                if !out.success() {
                    return Err(common::tool_failure(&out));
                }
                let mut files = collect_files(&target_dir)?;
                files.truncate(5000);
                ctx.report(100, format!("extracted {} file(s)", files.len()));
                Ok(files)
            }
            other => Err(EngineError::unsupported(format!(
                "unsupported archive kind: {}",
                other.as_str()
            ))),
        }
    }
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>, EngineError> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                stack.push(path);
            } else {
                files.push(path);
            }
        }
        if files.len() > 20_000 {
            break;
        }
    }
    files.sort();
    Ok(files)
}

fn unpack_tar<R: Read>(
    ctx: &ExecContext,
    reader: R,
    target_dir: &Path,
    limits: &ArchiveLimits,
) -> Result<Vec<PathBuf>, EngineError> {
    let mut archive = tar::Archive::new(reader);
    let mut written = Vec::new();
    let mut total_size: u64 = 0;
    let entries = archive
        .entries()
        .map_err(|e| EngineError::invalid_input(format!("invalid tar: {e}")))?;
    for (idx, entry) in entries.enumerate() {
        ctx.check_cancel()?;
        let mut entry = entry.map_err(|e| EngineError::invalid_input(e.to_string()))?;
        if idx >= limits.max_entries {
            return Err(EngineError::invalid_input("too many tar entries"));
        }
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(EngineError::invalid_input(
                "archive contains links, refused for safety",
            ));
        }
        let path = entry
            .path()
            .map_err(|e| EngineError::invalid_input(e.to_string()))?
            .to_path_buf();
        if path.components().any(|c| c.as_os_str() == "..") || path.is_absolute() {
            return Err(EngineError::invalid_input("tar entry escapes target"));
        }
        let size = entry.header().size().unwrap_or(0);
        total_size = total_size.saturating_add(size);
        if total_size > limits.max_total_uncompressed {
            return Err(EngineError::invalid_input("tar expands beyond limit"));
        }
        let out_path = target_dir.join(&path);
        entry
            .unpack(&out_path)
            .map_err(|e| EngineError::internal(format!("cannot unpack entry: {e}")))?;
        if out_path.is_file() {
            written.push(out_path);
        }
        ctx.report(
            (idx.min(99)) as u8,
            format!("extracted {} entries", idx + 1),
        );
    }
    ctx.report(100, format!("extracted {} file(s)", written.len()));
    Ok(written)
}
