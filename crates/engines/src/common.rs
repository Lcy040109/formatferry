//! 引擎共用工具：输出路径、时长探测、参数读取、错误映射。

use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::guard;
use formatferry_core::model::{output_path, Job};
use formatferry_core::registry::ExecContext;
use formatferry_core::util;
use std::path::{Path, PathBuf};

/// 在用户输出目录内生成新文件名，并做路径守卫。
pub fn out_path(
    ctx: &ExecContext,
    job: &Job,
    suffix: &str,
    ext: &str,
) -> Result<PathBuf, EngineError> {
    let primary = job
        .inputs
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("output"));
    let raw = output_path(&ctx.output_dir, &primary, suffix, ext);
    guard::ensure_within(&ctx.output_dir, &raw).map_err(|e| EngineError::internal(e.to_string()))
}

/// 一次性生成多个输出（拆分、批量）时使用带序号的名称，避免同一秒内重名。
pub fn out_path_indexed(
    ctx: &ExecContext,
    job: &Job,
    suffix: &str,
    index: usize,
    ext: &str,
) -> Result<PathBuf, EngineError> {
    let primary = job
        .inputs
        .first()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("output"));
    let base = output_path(
        &ctx.output_dir,
        &primary,
        &format!("{suffix}{index:03}"),
        ext,
    );
    guard::ensure_within(&ctx.output_dir, &base).map_err(|e| EngineError::internal(e.to_string()))
}

/// 工作目录中的临时文件（不进入用户输出目录）。
pub fn temp_path(ctx: &ExecContext, name: &str) -> PathBuf {
    ctx.work_dir.join(name)
}

/// 读取时长（秒），用于把 ffmpeg 的 `out_time` 换算成真实百分比。
pub fn ffprobe_duration(
    ffprobe: &Path,
    input: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Option<f64> {
    let args: Vec<String> = vec![
        "-v".into(),
        "error".into(),
        "-show_entries".into(),
        "format=duration".into(),
        "-of".into(),
        "default=noprint_wrappers=1:nokey=1".into(),
        input.to_string_lossy().to_string(),
    ];
    let out = util::run_command(
        ffprobe,
        &args,
        util::RunOptions::new(std::time::Duration::from_secs(30), cancel),
    )
    .ok()?;
    out.stdout.trim().parse::<f64>().ok()
}

pub fn require_param_str(job: &Job, key: &str) -> Result<String, EngineError> {
    job.param_str(key)
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| EngineError::invalid_input(format!("missing required parameter: {key}")))
}

pub fn clamp_i64(job: &Job, key: &str, default: i64, min: i64, max: i64) -> i64 {
    job.param_i64(key).unwrap_or(default).clamp(min, max)
}

pub fn clamp_f64(job: &Job, key: &str, default: f64, min: f64, max: f64) -> f64 {
    job.param_f64(key).unwrap_or(default).clamp(min, max)
}

/// 解析 `"1-3,5,8-"` 形式的页码表达式，返回 0 基页索引（按出现顺序，可重复）。
pub fn parse_page_spec(spec: &str, page_count: usize) -> Result<Vec<usize>, EngineError> {
    let mut pages = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let start = if a.trim().is_empty() {
                1
            } else {
                a.trim()
                    .parse::<usize>()
                    .map_err(|_| EngineError::invalid_input(format!("bad page range: {part}")))?
            };
            let end = if b.trim().is_empty() {
                page_count
            } else {
                b.trim()
                    .parse::<usize>()
                    .map_err(|_| EngineError::invalid_input(format!("bad page range: {part}")))?
            };
            if start == 0 || end == 0 || start > end || end > page_count {
                return Err(EngineError::invalid_input(format!(
                    "page range {part} is outside 1..{page_count}"
                )));
            }
            for p in start..=end {
                pages.push(p - 1);
            }
        } else {
            let p = part
                .parse::<usize>()
                .map_err(|_| EngineError::invalid_input(format!("bad page number: {part}")))?;
            if p == 0 || p > page_count {
                return Err(EngineError::invalid_input(format!(
                    "page {p} is outside 1..{page_count}"
                )));
            }
            pages.push(p - 1);
        }
    }
    if pages.is_empty() {
        return Err(EngineError::invalid_input("page selection is empty"));
    }
    Ok(pages)
}

pub fn tool_failure(out: &util::CmdOutput) -> EngineError {
    EngineError::new(
        EngineErrorKind::ToolFailed,
        format!("{} exited with {:?}", out.command, out.code),
    )
    .with_command(out.command.clone())
    .with_stderr(out.tail(15))
}
