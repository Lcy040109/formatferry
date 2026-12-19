//! 图片引擎：包装 ImageMagick 6（`convert`）或 7（`magick`）。
//!
//! 图片转 PDF 不依赖 ImageMagick 的 PDF 写策略（部分发行版默认禁用）：
//! 先用 ImageMagick 统一成 RGB JPEG，再由 lopdf 直接写多页 PDF。

use crate::common;
use crate::pdf;
use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext};
use formatferry_core::util::{self, RunOptions};
use std::path::{Path, PathBuf};

const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff", "ico", "heic", "heif", "avif", "svg",
];

pub struct ImageMagickEngine {
    /// 运行时解析：v7 用 `magick`，v6 用 `convert`。
    binary: std::sync::Mutex<Option<PathBuf>>,
}

impl ImageMagickEngine {
    pub fn new() -> Self {
        ImageMagickEngine {
            binary: std::sync::Mutex::new(None),
        }
    }

    fn resolve(&self) -> Option<PathBuf> {
        if let Ok(guard) = self.binary.lock() {
            if let Some(path) = guard.as_ref() {
                return Some(path.clone());
            }
        }
        let found = util::find_tool("magick").or_else(|| util::find_tool("convert"));
        if let (Some(path), Ok(mut guard)) = (found.clone(), self.binary.lock()) {
            *guard = Some(path);
        }
        found
    }

    fn run(&self, ctx: &ExecContext, args: Vec<String>) -> Result<util::CmdOutput, EngineError> {
        let binary = self
            .resolve()
            .ok_or_else(|| EngineError::tool_missing("ImageMagick (magick/convert)"))?;
        let mut opts = RunOptions::new(ctx.timeout(), &ctx.cancel).workdir(&ctx.work_dir);
        opts.on_output = None;
        let out = util::run_command(&binary, &args, opts)?;
        if !out.success() {
            return Err(common::tool_failure(&out));
        }
        Ok(out)
    }

    fn identify(&self, ctx: &ExecContext, input: &Path) -> Option<(u32, u32)> {
        let binary = self.resolve()?;
        // ImageMagick 7（magick）与 6（identify）参数一致，只是可执行文件名不同
        let args: Vec<String> = vec![
            "identify".into(),
            "-format".into(),
            "%w %h".into(),
            input.to_string_lossy().to_string(),
        ];
        let program = if binary.file_name().map(|n| n == "magick").unwrap_or(false) {
            binary
        } else {
            util::find_tool("identify")?
        };
        let out = util::run_command(
            &program,
            &args,
            RunOptions::new(std::time::Duration::from_secs(30), &ctx.cancel),
        )
        .ok()?;
        let text = out.stdout.trim();
        let (w, h) = text.split_once(' ')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    }
}

impl Default for ImageMagickEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn op(
    id: &str,
    title_zh: &str,
    title_en: &str,
    input_min: usize,
    input_max: usize,
    output_ext: &str,
    params: Vec<ParamSpec>,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: "imagemagick".into(),
        category: Category::Image,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min,
        input_max,
        input_exts: IMAGE_EXTS.iter().map(|s| s.to_string()).collect(),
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

impl Engine for ImageMagickEngine {
    fn id(&self) -> &'static str {
        "imagemagick"
    }

    fn probe(&self) -> EngineProbe {
        let Some(binary) = self.resolve() else {
            return EngineProbe::missing(
                "magick",
                "未检测到 ImageMagick。安装后把 magick（v7）或 convert（v6）加入 PATH。",
                "ImageMagick not found. Install it and add magick (v7) or convert (v6) to PATH.",
            );
        };
        let name = binary
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let version = util::tool_version(&binary, &["-version"]);
        let mut probe = EngineProbe::available(vec![ToolProbe {
            name,
            path: Some(binary.to_string_lossy().to_string()),
            version: version.clone(),
            ok: true,
        }]);
        probe.version = version;
        probe
    }

    fn operations(&self) -> Vec<OperationInfo> {
        vec![
            note(
                op(
                    "image.convert",
                    "图片格式转换",
                    "Convert image",
                    1,
                    1,
                    "jpg",
                    vec![
                        ParamSpec::choice(
                            "format",
                            "输出格式",
                            "Format",
                            "jpg",
                            &["jpg", "png", "webp", "gif", "bmp", "tiff", "avif"],
                        ),
                        ParamSpec::int("quality", "质量（1-100）", "Quality (1-100)", 88, 1, 100),
                        ParamSpec::int("width", "宽度（0=保持）", "Width (0 = keep)", 0, 0, 20000),
                        ParamSpec::int("height", "高度（0=保持）", "Height (0 = keep)", 0, 0, 20000),
                    ],
                ),
                "有损格式（JPG/WebP/AVIF）重复转换会累积画质损失；PNG 无损但体积更大。",
                "Repeated conversions to lossy formats (JPG/WebP/AVIF) accumulate quality loss; PNG is lossless but larger.",
            ),
            note(
                op(
                    "image.compress",
                    "图片压缩",
                    "Compress image",
                    1,
                    1,
                    "jpg",
                    vec![
                        ParamSpec::int("quality", "质量（1-100）", "Quality (1-100)", 72, 1, 100),
                        ParamSpec::int("max_dim", "最长边上限（0=保持）", "Max side (0 = keep)", 0, 0, 20000),
                    ],
                ),
                "通过降质量与限制尺寸压缩；透明图片会被压成 JPEG 并填充白底。",
                "Compresses by lowering quality and optionally limiting size; transparent images become JPEG on white.",
            ),
            note(
                op(
                    "image.resize",
                    "图片缩放",
                    "Resize image",
                    1,
                    1,
                    "png",
                    vec![
                        ParamSpec::int("width", "宽度（0=按比例）", "Width (0 = auto)", 0, 0, 20000),
                        ParamSpec::int("height", "高度（0=按比例）", "Height (0 = auto)", 0, 0, 20000),
                        ParamSpec::choice("mode", "适配方式", "Mode", "fit", &["fit", "exact", "percent"]),
                        ParamSpec::int("percent", "百分比（mode=percent）", "Percent", 50, 1, 1000),
                    ],
                ),
                "fit 保持比例（只缩不放），exact 允许变形，percent 按比例缩放。",
                "fit keeps aspect ratio (never upscales), exact allows distortion, percent scales by ratio.",
            ),
            note(
                op(
                    "image.crop",
                    "图片裁剪",
                    "Crop image",
                    1,
                    1,
                    "png",
                    vec![
                        ParamSpec::int("x", "左上角 X", "X", 0, 0, 20000),
                        ParamSpec::int("y", "左上角 Y", "Y", 0, 0, 20000),
                        ParamSpec::int("width", "宽度", "Width", 100, 1, 20000),
                        ParamSpec::int("height", "高度", "Height", 100, 1, 20000),
                    ],
                ),
                "裁剪区域超出图片时，ImageMagick 会按实际边界截断，结果以输出图片为准。",
                "If the crop box exceeds the image, ImageMagick clamps to the actual bounds.",
            ),
            note(
                op(
                    "image.rotate",
                    "图片旋转 / 翻转",
                    "Rotate image",
                    1,
                    1,
                    "png",
                    vec![ParamSpec::choice(
                        "angle",
                        "角度",
                        "Angle",
                        "90",
                        &["90", "180", "270", "flip", "flop"],
                    )],
                ),
                "flip 为上下翻转，flop 为左右镜像。",
                "flip mirrors vertically, flop mirrors horizontally.",
            ),
            note(
                op(
                    "image.batch_convert",
                    "批量图片转换",
                    "Batch convert",
                    1,
                    100,
                    "jpg",
                    vec![
                        ParamSpec::choice("format", "输出格式", "Format", "webp", &["jpg", "png", "webp", "avif"]),
                        ParamSpec::int("quality", "质量", "Quality", 85, 1, 100),
                        ParamSpec::int("max_dim", "最长边上限（0=保持）", "Max side (0 = keep)", 0, 0, 20000),
                    ],
                ),
                "每个输入生成一个同名输出，单个文件失败不会中断其他文件，最终报告失败项。",
                "One output per input; a single failure does not abort the batch, and failed items are reported.",
            ),
            note(
                op(
                    "image.to_pdf",
                    "图片转 PDF",
                    "Images to PDF",
                    1,
                    100,
                    "pdf",
                    vec![
                        ParamSpec::choice("page_size", "页面", "Page size", "a4", &["a4", "fit"]),
                        ParamSpec::int("quality", "JPEG 质量", "JPEG quality", 88, 40, 100),
                    ],
                ),
                "图片按比例居中放入 A4 页面；文字不可选中（图片本身就是位图）。",
                "Images are centered on A4 pages; there is no text layer because the source is a bitmap.",
            ),
            note(
                op(
                    "image.strip_exif",
                    "清除 EXIF / 元数据",
                    "Strip metadata",
                    1,
                    1,
                    "jpg",
                    vec![],
                ),
                "移除 EXIF、GPS 与 ICC 等元数据，用于隐私清理；会同时移除拍摄方向信息。",
                "Removes EXIF, GPS and ICC metadata for privacy; orientation data is removed too.",
            ),
        ]
    }

    fn availability(&self, _op_id: &str) -> Option<Availability> {
        if self.resolve().is_some() {
            None
        } else {
            Some(Availability::ToolMissing {
                tool: "magick".into(),
                reason_zh: "需要 ImageMagick".into(),
                reason_en: "ImageMagick is required".into(),
            })
        }
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        match job.op.as_str() {
            "image.convert" => self.convert(ctx, job),
            "image.compress" => self.compress(ctx, job),
            "image.resize" => self.resize(ctx, job),
            "image.crop" => self.crop(ctx, job),
            "image.rotate" => self.rotate(ctx, job),
            "image.batch_convert" => self.batch(ctx, job),
            "image.to_pdf" => self.to_pdf(ctx, job),
            "image.strip_exif" => self.strip(ctx, job),
            other => Err(EngineError::unsupported(format!(
                "image engine has no op {other}"
            ))),
        }
    }
}

impl ImageMagickEngine {
    fn write(
        &self,
        ctx: &ExecContext,
        input: &Path,
        output: &Path,
        ops: &[String],
        quality: Option<i64>,
    ) -> Result<(), EngineError> {
        let mut args: Vec<String> = vec![input.to_string_lossy().to_string()];
        args.extend(ops.iter().cloned());
        if let Some(q) = quality {
            args.extend(["-quality".into(), q.to_string()]);
        }
        args.push(output.to_string_lossy().to_string());
        self.run(ctx, args)?;
        Ok(())
    }

    fn convert(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "jpg".into());
        let quality = common::clamp_i64(job, "quality", 88, 1, 100);
        let width = common::clamp_i64(job, "width", 0, 0, 20000);
        let height = common::clamp_i64(job, "height", 0, 0, 20000);
        let mut ops = Vec::new();
        if width > 0 || height > 0 {
            let w = if width > 0 {
                width.to_string()
            } else {
                "".into()
            };
            let h = if height > 0 {
                height.to_string()
            } else {
                "".into()
            };
            ops.extend(["-resize".into(), format!("{w}x{h}>")]);
        }
        if matches!(format.as_str(), "jpg" | "jpeg") {
            ops.extend([
                "-background".into(),
                "white".into(),
                "-alpha".into(),
                "remove".into(),
                "-alpha".into(),
                "off".into(),
            ]);
        }
        let output = common::out_path(ctx, job, "converted", &format)?;
        self.write(ctx, &job.inputs[0], &output, &ops, Some(quality))?;
        Ok(vec![output])
    }

    fn compress(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let quality = common::clamp_i64(job, "quality", 72, 1, 100);
        let max_dim = common::clamp_i64(job, "max_dim", 0, 0, 20000);
        let mut ops: Vec<String> = Vec::new();
        if max_dim > 0 {
            ops.extend(["-resize".into(), format!("{max_dim}x{max_dim}>")]);
        }
        ops.extend([
            "-strip".into(),
            "-background".into(),
            "white".into(),
            "-alpha".into(),
            "remove".into(),
            "-alpha".into(),
            "off".into(),
            "-sampling-factor".into(),
            "4:2:0".into(),
        ]);
        let output = common::out_path(ctx, job, "compressed", "jpg")?;
        self.write(ctx, &job.inputs[0], &output, &ops, Some(quality))?;
        let before = util::file_size(&job.inputs[0]);
        let after = util::file_size(&output);
        ctx.report(
            100,
            format!(
                "{} -> {}",
                util::human_bytes(before),
                util::human_bytes(after)
            ),
        );
        Ok(vec![output])
    }

    fn resize(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let width = common::clamp_i64(job, "width", 0, 0, 20000);
        let height = common::clamp_i64(job, "height", 0, 0, 20000);
        let mode = job.param_str("mode").unwrap_or_else(|| "fit".into());
        let percent = common::clamp_i64(job, "percent", 50, 1, 1000);
        let geometry = match mode.as_str() {
            "percent" => format!("{percent}%"),
            "exact" => format!("{}x{}!", width.max(1), height.max(1)),
            _ => {
                if width == 0 && height == 0 {
                    return Err(EngineError::invalid_input(
                        "resize needs width or height (or mode=percent)",
                    ));
                }
                let w = if width > 0 {
                    width.to_string()
                } else {
                    "".into()
                };
                let h = if height > 0 {
                    height.to_string()
                } else {
                    "".into()
                };
                format!("{w}x{h}>")
            }
        };
        let ext = job.inputs[0]
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "png".into());
        let output = common::out_path(ctx, job, "resized", &ext)?;
        self.write(
            ctx,
            &job.inputs[0],
            &output,
            &["-resize".into(), geometry],
            None,
        )?;
        Ok(vec![output])
    }

    fn crop(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let x = common::clamp_i64(job, "x", 0, 0, 20000);
        let y = common::clamp_i64(job, "y", 0, 0, 20000);
        let width = common::clamp_i64(job, "width", 100, 1, 20000);
        let height = common::clamp_i64(job, "height", 100, 1, 20000);
        let ext = job.inputs[0]
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "png".into());
        let output = common::out_path(ctx, job, "cropped", &ext)?;
        self.write(
            ctx,
            &job.inputs[0],
            &output,
            &[
                "-crop".into(),
                format!("{width}x{height}+{x}+{y}"),
                "+repage".into(),
            ],
            None,
        )?;
        Ok(vec![output])
    }

    fn rotate(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let angle = job.param_str("angle").unwrap_or_else(|| "90".into());
        let ext = job.inputs[0]
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "png".into());
        let output = common::out_path(ctx, job, "rotated", &ext)?;
        let ops = match angle.as_str() {
            "flip" => vec!["-flip".to_string()],
            "flop" => vec!["-flop".to_string()],
            other => vec!["-rotate".to_string(), other.to_string()],
        };
        self.write(ctx, &job.inputs[0], &output, &ops, None)?;
        Ok(vec![output])
    }

    fn batch(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "webp".into());
        let quality = common::clamp_i64(job, "quality", 85, 1, 100);
        let max_dim = common::clamp_i64(job, "max_dim", 0, 0, 20000);
        let total = job.inputs.len();
        let mut outputs = Vec::new();
        let mut failures = Vec::new();

        for (idx, input) in job.inputs.iter().enumerate() {
            ctx.check_cancel()?;
            if max_dim > 0 {
                ctx.report(
                    ((idx as f32 / total as f32) * 100.0) as u8,
                    format!(
                        "{}/{} {}",
                        idx + 1,
                        total,
                        input.file_name().unwrap_or_default().to_string_lossy()
                    ),
                );
            }
            let out = common::out_path_indexed(ctx, job, "batch", idx + 1, &format)?;
            let mut ops: Vec<String> = Vec::new();
            if max_dim > 0 {
                ops.extend(["-resize".into(), format!("{max_dim}x{max_dim}>")]);
            }
            if matches!(format.as_str(), "jpg" | "jpeg") {
                ops.extend([
                    "-background".into(),
                    "white".into(),
                    "-alpha".into(),
                    "remove".into(),
                ]);
            }
            match self.write(ctx, input, &out, &ops, Some(quality)) {
                Ok(()) => outputs.push(out),
                Err(e) => failures.push(format!("{}: {}", input.display(), e.message)),
            }
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 100.0) as u8,
                format!("batch {}/{}", idx + 1, total),
            );
        }

        if outputs.is_empty() {
            return Err(EngineError::new(
                EngineErrorKind::ToolFailed,
                format!(
                    "all {} files failed: {}",
                    failures.len(),
                    failures.join("; ")
                ),
            ));
        }
        if !failures.is_empty() {
            ctx.note(format!(
                "{} of {total} files failed: {}",
                failures.len(),
                failures.join("; ")
            ));
        }
        Ok(outputs)
    }

    fn to_pdf(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let quality = common::clamp_i64(job, "quality", 88, 40, 100);
        let mut prepared: Vec<(PathBuf, u32, u32)> = Vec::new();
        let total = job.inputs.len();
        for (idx, input) in job.inputs.iter().enumerate() {
            ctx.check_cancel()?;
            let temp = ctx.work_dir.join(format!("page-{idx:03}.jpg"));
            let mut ops = vec![
                "-background".to_string(),
                "white".into(),
                "-alpha".into(),
                "remove".into(),
                "-alpha".into(),
                "off".into(),
                "-colorspace".into(),
                "sRGB".into(),
            ];
            if total > 1 {
                ops.extend(["-resize".into(), "2000x2000>".into()]);
            }
            self.write(ctx, input, &temp, &ops, Some(quality))?;
            let (w, h) = self
                .identify(ctx, &temp)
                .ok_or_else(|| EngineError::internal("cannot read prepared image size"))?;
            prepared.push((temp, w, h));
            ctx.report(
                (((idx + 1) as f32 / total as f32) * 60.0) as u8,
                format!("prepared {}/{} image(s)", idx + 1, total),
            );
        }
        let output = common::out_path(ctx, job, "album", "pdf")?;
        pdf::images_to_pdf(&prepared, &output)?;
        ctx.report(100, format!("wrote {} page(s)", prepared.len()));
        Ok(vec![output])
    }

    fn strip(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let ext = job.inputs[0]
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .unwrap_or_else(|| "jpg".into());
        let output = common::out_path(ctx, job, "clean", &ext)?;
        self.write(ctx, &job.inputs[0], &output, &["-strip".into()], Some(92))?;
        Ok(vec![output])
    }
}
