//! 音视频引擎：包装 FFmpeg。
//!
//! 进度来自 ffmpeg 自身 `-progress` 的 `out_time_ms`，按 ffprobe 探测到的总时长换算；
//! 无法探测时长时进度保持 0 并在消息里说明“进度未知”，绝不编造百分比。

use crate::common;
use formatferry_core::error::{EngineError, EngineErrorKind};
use formatferry_core::model::*;
use formatferry_core::registry::{Engine, ExecContext, PlannedOp};
use formatferry_core::util::{self, RunOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const VIDEO_EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "ts", "m4v",
];
const AUDIO_EXTS: &[&str] = &[
    "mp3", "wav", "flac", "aac", "m4a", "ogg", "opus", "wma", "aiff",
];

pub struct FfmpegEngine;

impl FfmpegEngine {
    pub fn new() -> Self {
        FfmpegEngine
    }
}

impl Default for FfmpegEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn op(
    id: &str,
    category: Category,
    title_zh: &str,
    title_en: &str,
    input_exts: &[&str],
    input_min: usize,
    input_max: usize,
    output_ext: &str,
    param_specs: Vec<ParamSpec>,
) -> OperationInfo {
    OperationInfo {
        id: id.into(),
        engine: "ffmpeg".into(),
        category,
        title_zh: title_zh.into(),
        title_en: title_en.into(),
        input_min,
        input_max,
        input_exts: input_exts.iter().map(|s| s.to_string()).collect(),
        output_ext: output_ext.into(),
        param_specs,
        quality_note_zh: None,
        quality_note_en: None,
    }
}

fn video_exts() -> Vec<&'static str> {
    VIDEO_EXTS.to_vec()
}

fn note(mut info: OperationInfo, zh: &str, en: &str) -> OperationInfo {
    info.quality_note_zh = Some(zh.into());
    info.quality_note_en = Some(en.into());
    info
}

impl Engine for FfmpegEngine {
    fn id(&self) -> &'static str {
        "ffmpeg"
    }

    fn probe(&self) -> EngineProbe {
        let mut tools = Vec::new();
        let mut ok = true;
        let mut version = None;
        for (name, args) in [("ffmpeg", vec!["-version"]), ("ffprobe", vec!["-version"])] {
            match util::find_tool(name) {
                Some(path) => {
                    let v = util::tool_version(&path, &args);
                    if name == "ffmpeg" {
                        version = v.clone();
                    }
                    tools.push(ToolProbe {
                        name: name.into(),
                        path: Some(path.to_string_lossy().to_string()),
                        version: v,
                        ok: true,
                    });
                }
                None => {
                    ok = false;
                    tools.push(ToolProbe {
                        name: name.into(),
                        path: None,
                        version: None,
                        ok: false,
                    });
                }
            }
        }
        if ok {
            let mut probe = EngineProbe::available(tools);
            probe.version = version;
            probe
        } else {
            let mut probe = EngineProbe::missing(
                "ffmpeg",
                "未检测到 FFmpeg。桌面端请安装 ffmpeg 并加入 PATH，或把可执行文件放进 FORMATFERRY_TOOLS_DIR 指向的目录。",
                "FFmpeg was not found. Install it and add it to PATH, or place the binaries in FORMATFERRY_TOOLS_DIR.",
            );
            probe.tools = tools;
            probe
        }
    }

    fn operations(&self) -> Vec<OperationInfo> {
        let v = video_exts();
        vec![
            note(
                op(
                    "media.video.convert",
                    Category::Video,
                    "视频转换 / 重编码",
                    "Convert video",
                    &v,
                    1,
                    1,
                    "mp4",
                    vec![
                        ParamSpec::choice("format", "输出容器", "Container", "mp4", &["mp4", "mkv", "webm", "mov"]),
                        ParamSpec::choice("codec", "视频编码", "Video codec", "auto", &["auto", "h264", "h265", "vp9", "av1"]),
                        ParamSpec::int("crf", "质量（CRF 越小越清晰）", "Quality (lower CRF = better)", 23, 0, 51),
                        ParamSpec::choice("preset", "编码速度", "Preset", "medium", &["ultrafast", "fast", "medium", "slow"]),
                        ParamSpec::int("width", "宽度（0=保持）", "Width (0 = keep)", 0, 0, 7680),
                        ParamSpec::int("fps", "帧率（0=保持）", "Frame rate (0 = keep)", 0, 0, 240),
                    ],
                ),
                "重编码会重新压缩画面；需要逐帧精确剪切或改分辨率时必须重编码。",
                "Re-encoding recompresses the picture; required for exact cuts, scaling or frame-rate changes.",
            ),
            note(
                op(
                    "media.video.compress",
                    Category::Video,
                    "视频压缩",
                    "Compress video",
                    &v,
                    1,
                    1,
                    "mp4",
                    vec![
                        ParamSpec::choice("level", "压缩强度", "Strength", "balanced", &["light", "balanced", "strong"]),
                        ParamSpec::int("max_height", "最大高度（0=保持）", "Max height (0 = keep)", 0, 0, 4320),
                    ],
                ),
                "压缩通过降低码率实现，画质会有损失；强度越高文件越小。",
                "Compression lowers the bitrate, so quality drops. Stronger settings mean smaller files.",
            ),
            note(
                op(
                    "media.video.trim",
                    Category::Video,
                    "视频裁剪（时间段）",
                    "Trim video",
                    &v,
                    1,
                    1,
                    "mp4",
                    vec![
                        ParamSpec::int("start_secs", "开始时间（秒）", "Start (seconds)", 0, 0, 86400),
                        ParamSpec::int("end_secs", "结束时间（秒，0=结尾）", "End (seconds, 0 = to end)", 0, 0, 86400),
                    ],
                ),
                "按时间点裁剪，采用重编码保证切点准确，输出为 MP4（H.264/AAC）。",
                "Time-based trim with re-encoding for frame accuracy; output is MP4 (H.264/AAC).",
            ),
            note(
                op(
                    "media.video.merge",
                    Category::Video,
                    "视频合并",
                    "Merge videos",
                    &v,
                    2,
                    20,
                    "mp4",
                    vec![ParamSpec::choice("format", "输出容器", "Container", "mp4", &["mp4", "mkv"])],
                ),
                "合并会统一到第一个视频的分辨率与帧率，其余视频按比例缩放并加黑边；音轨统一为 AAC 48kHz 立体声。",
                "All clips are normalized to the first clip's resolution and frame rate (letterboxed), with AAC 48kHz stereo audio.",
            ),
            note(
                op(
                    "media.video.to_gif",
                    Category::Video,
                    "视频转 GIF",
                    "Video to GIF",
                    &v,
                    1,
                    1,
                    "gif",
                    vec![
                        ParamSpec::int("fps", "帧率", "Frame rate", 12, 1, 30),
                        ParamSpec::int("width", "宽度（px）", "Width (px)", 480, 64, 1920),
                        ParamSpec::int("start_secs", "开始（秒）", "Start (s)", 0, 0, 86400),
                        ParamSpec::int("duration_secs", "时长（秒，0=全部）", "Duration (s, 0 = all)", 0, 0, 600),
                    ],
                ),
                "GIF 只有 256 色且无音轨，文件通常比视频更大，适合短片段。",
                "GIF is limited to 256 colors and has no audio; files are often larger than the source video.",
            ),
            note(
                op(
                    "media.audio.extract",
                    Category::Audio,
                    "提取音频",
                    "Extract audio",
                    &[VIDEO_EXTS, AUDIO_EXTS].concat(),
                    1,
                    1,
                    "mp3",
                    vec![
                        ParamSpec::choice("format", "输出格式", "Format", "mp3", &["mp3", "aac", "m4a", "wav", "flac", "ogg", "opus"]),
                        ParamSpec::int("bitrate_kbps", "码率（kbps）", "Bitrate (kbps)", 192, 32, 512),
                    ],
                ),
                "从视频中抽取音轨，按所选格式重新编码；无音轨的视频会明确报错。",
                "Extracts the audio track and re-encodes to the chosen format; videos without audio fail with a clear error.",
            ),
            note(
                op(
                    "media.audio.convert",
                    Category::Audio,
                    "音频格式转换",
                    "Convert audio",
                    AUDIO_EXTS,
                    1,
                    1,
                    "mp3",
                    vec![
                        ParamSpec::choice("format", "输出格式", "Format", "mp3", &["mp3", "wav", "flac", "aac", "m4a", "ogg", "opus"]),
                        ParamSpec::int("bitrate_kbps", "码率（kbps，无损格式忽略）", "Bitrate (kbps, ignored for lossless)", 192, 32, 512),
                        ParamSpec::choice("sample_rate", "采样率", "Sample rate", "0", &["0", "22050", "44100", "48000"]),
                        ParamSpec::choice("channels", "声道", "Channels", "0", &["0", "1", "2"]),
                    ],
                ),
                "有损格式之间转换会二次损失音质；FLAC/WAV 为无损。",
                "Converting between lossy formats loses quality again; FLAC/WAV are lossless.",
            ),
            note(
                op(
                    "media.audio.trim",
                    Category::Audio,
                    "音频裁剪",
                    "Trim audio",
                    AUDIO_EXTS,
                    1,
                    1,
                    "mp3",
                    vec![
                        ParamSpec::int("start_secs", "开始（秒）", "Start (s)", 0, 0, 86400),
                        ParamSpec::int("end_secs", "结束（秒，0=结尾）", "End (s, 0 = to end)", 0, 0, 86400),
                        ParamSpec::choice("format", "输出格式", "Format", "mp3", &["mp3", "wav", "flac", "m4a", "ogg"]),
                    ],
                ),
                "按时间裁剪音频片段。",
                "Trims an audio range.",
            ),
            note(
                op(
                    "media.audio.merge",
                    Category::Audio,
                    "音频合并（顺序拼接）",
                    "Merge audio",
                    AUDIO_EXTS,
                    2,
                    30,
                    "mp3",
                    vec![
                        ParamSpec::choice("format", "输出格式", "Format", "mp3", &["mp3", "wav", "flac", "m4a"]),
                        ParamSpec::int("bitrate_kbps", "码率（kbps）", "Bitrate (kbps)", 192, 32, 512),
                    ],
                ),
                "按文件顺序首尾相接，不混音；各文件采样率不同会自动重采样。",
                "Concatenates files in order (no mixing); differing sample rates are resampled.",
            ),
            note(
                op(
                    "media.audio.normalize",
                    Category::Audio,
                    "音量归一化",
                    "Normalize volume",
                    AUDIO_EXTS,
                    1,
                    1,
                    "mp3",
                    vec![
                        ParamSpec::choice("target", "响度目标（LUFS）", "Loudness target (LUFS)", "-16", &["-14", "-16", "-23"]),
                        ParamSpec::choice("format", "输出格式", "Format", "mp3", &["mp3", "wav", "flac", "m4a"]),
                    ],
                ),
                "使用 EBU R128 单遍响度归一化，适合播客/短视频；不改变动态处理器设置。",
                "Single-pass EBU R128 loudness normalization, suitable for podcasts and short video.",
            ),
        ]
    }

    fn planned(&self) -> Vec<PlannedOp> {
        vec![PlannedOp {
            info: op(
                "media.video.hardware_encode",
                Category::Video,
                "硬件编码加速",
                "Hardware encoding",
                &video_exts(),
                1,
                1,
                "mp4",
                vec![],
            ),
            note_zh: "VAAPI / VideoToolbox / MediaCodec 需要按平台分别接入与真机验证，尚未实现（不会静默降级为软件编码）。".into(),
            note_en: "Hardware encoders need per-platform integration and device validation; not implemented yet.".into(),
        }]
    }

    fn run(&self, ctx: &ExecContext, job: &Job) -> Result<Vec<PathBuf>, EngineError> {
        let ffmpeg = util::require_tool("ffmpeg")?;
        let ffprobe = util::require_tool("ffprobe")?;
        let input = job
            .inputs
            .first()
            .ok_or_else(|| EngineError::invalid_input("no input"))?;
        let duration = common::ffprobe_duration(&ffprobe, input, &ctx.cancel);

        match job.op.as_str() {
            "media.video.convert" => self.video_convert(ctx, job, &ffmpeg, duration),
            "media.video.compress" => self.video_compress(ctx, job, &ffmpeg, &ffprobe, duration),
            "media.video.trim" => self.video_trim(ctx, job, &ffmpeg, duration),
            "media.video.merge" => self.video_merge(ctx, job, &ffmpeg, &ffprobe),
            "media.video.to_gif" => self.video_to_gif(ctx, job, &ffmpeg, duration),
            "media.audio.extract" => self.audio_from_video(ctx, job, &ffmpeg, duration),
            "media.audio.convert" => self.audio_convert(ctx, job, &ffmpeg, duration),
            "media.audio.trim" => self.audio_trim(ctx, job, &ffmpeg, duration),
            "media.audio.merge" => self.audio_merge(ctx, job, &ffmpeg),
            "media.audio.normalize" => self.audio_normalize(ctx, job, &ffmpeg, duration),
            other => Err(EngineError::unsupported(format!(
                "ffmpeg engine has no op {other}"
            ))),
        }
    }
}

impl FfmpegEngine {
    fn base_args() -> Vec<String> {
        vec![
            "-hide_banner".into(),
            "-nostdin".into(),
            "-loglevel".into(),
            "error".into(),
            "-progress".into(),
            "pipe:2".into(),
            "-nostats".into(),
            "-y".into(),
        ]
    }

    fn run_ffmpeg(
        ctx: &ExecContext,
        ffmpeg: &Path,
        mut args: Vec<String>,
        total_secs: Option<f64>,
        label: &str,
    ) -> Result<(), EngineError> {
        let mut full = Self::base_args();
        full.append(&mut args);

        let duration = total_secs.filter(|d| *d > 0.0);
        let buffered = Arc::new(Mutex::new(String::new()));
        let progress = ctx.progress.clone();
        let label_owned = label.to_string();
        let cancel = ctx.cancel.clone();
        let cb: util::OutputCallback = Arc::new(move |chunk: &str| {
            let mut buf = match buffered.lock() {
                Ok(b) => b,
                Err(_) => return,
            };
            buf.push_str(chunk);
            if buf.len() > 8192 {
                let cut = buf.len() - 8192;
                buf.drain(..cut);
            }
            if let (Some((processed, speed)), Some(total)) =
                (util::parse_ffmpeg_progress(&buf), duration)
            {
                let pct = ((processed / total) * 100.0).clamp(0.0, 99.0) as u8;
                let speed_text = speed.map(|s| format!(" {s:.2}x")).unwrap_or_default();
                progress(
                    pct,
                    &format!("{label_owned} {processed:.1}s/{total:.1}s{speed_text}"),
                );
            }
        });

        let mut opts = RunOptions::new(ctx.timeout(), &cancel).on_output(cb);
        opts.workdir = Some(&ctx.work_dir);
        let out = util::run_command(ffmpeg, &full, opts)?;
        if !out.success() {
            let msg = out.tail(12);
            return Err(EngineError::new(
                EngineErrorKind::ToolFailed,
                format!("{label} failed: ffmpeg exited with {:?}", out.code),
            )
            .with_command(out.command.clone())
            .with_stderr(msg));
        }
        Ok(())
    }

    fn audio_codec_args(
        format: &str,
        bitrate_kbps: i64,
        sample_rate: &str,
        channels: &str,
    ) -> Vec<String> {
        let mut args = Vec::new();
        match format {
            "mp3" => {
                args.extend([
                    "-c:a".into(),
                    "libmp3lame".into(),
                    "-b:a".into(),
                    format!("{bitrate_kbps}k"),
                ]);
            }
            "aac" | "m4a" => {
                args.extend([
                    "-c:a".into(),
                    "aac".into(),
                    "-b:a".into(),
                    format!("{bitrate_kbps}k"),
                ]);
            }
            "flac" => {
                args.extend(["-c:a".into(), "flac".into()]);
            }
            "wav" => {
                args.extend(["-c:a".into(), "pcm_s16le".into()]);
            }
            "ogg" => {
                args.extend([
                    "-c:a".into(),
                    "libvorbis".into(),
                    "-b:a".into(),
                    format!("{bitrate_kbps}k"),
                ]);
            }
            "opus" => {
                args.extend([
                    "-c:a".into(),
                    "libopus".into(),
                    "-b:a".into(),
                    format!("{bitrate_kbps}k"),
                ]);
            }
            _ => {
                args.extend(["-c:a".into(), "copy".into()]);
            }
        }
        if sample_rate != "0" && !sample_rate.is_empty() {
            args.extend(["-ar".into(), sample_rate.to_string()]);
        }
        if channels != "0" && !channels.is_empty() {
            args.extend(["-ac".into(), channels.to_string()]);
        }
        args
    }

    fn video_convert(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "mp4".into());
        let codec = job.param_str("codec").unwrap_or_else(|| "auto".into());
        let crf = common::clamp_i64(job, "crf", 23, 0, 51);
        let preset = job.param_str("preset").unwrap_or_else(|| "medium".into());
        let width = common::clamp_i64(job, "width", 0, 0, 7680);
        let fps = common::clamp_i64(job, "fps", 0, 0, 240);
        if !["mp4", "mkv", "webm", "mov"].contains(&format.as_str()) {
            return Err(EngineError::unsupported(format!(
                "unsupported container: {format}"
            )));
        }
        let input = &job.inputs[0];
        let output = common::out_path(ctx, job, "convert", &format)?;

        let mut args = vec!["-i".to_string(), input.to_string_lossy().to_string()];
        if width > 0 {
            args.extend(["-vf".into(), format!("scale={width}:-2:flags=lanczos")]);
        }
        if fps > 0 && width == 0 {
            args.extend(["-vf".into(), format!("fps={fps}")]);
        } else if fps > 0 {
            let last = args.iter().position(|a| a == "-vf").map(|i| i + 1);
            if let Some(idx) = last {
                args[idx] = format!("{},fps={fps}", args[idx]);
            }
        }

        let effective_codec = match codec.as_str() {
            "auto" => match format.as_str() {
                "webm" => "vp9",
                _ => "h264",
            },
            other => other,
        };

        match effective_codec {
            "h264" => args.extend([
                "-c:v".into(),
                "libx264".into(),
                "-crf".into(),
                crf.to_string(),
                "-preset".into(),
                preset.clone(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]),
            "h265" => args.extend([
                "-c:v".into(),
                "libx265".into(),
                "-crf".into(),
                crf.to_string(),
                "-preset".into(),
                preset.clone(),
                "-tag:v".into(),
                "hvc1".into(),
            ]),
            "vp9" => args.extend([
                "-c:v".into(),
                "libvpx-vp9".into(),
                "-crf".into(),
                crf.to_string(),
                "-b:v".into(),
                "0".into(),
                "-row-mt".into(),
                "1".into(),
            ]),
            "av1" => args.extend([
                "-c:v".into(),
                "libaom-av1".into(),
                "-crf".into(),
                crf.to_string(),
                "-b:v".into(),
                "0".into(),
                "-cpu-used".into(),
                "6".into(),
            ]),
            other => {
                return Err(EngineError::unsupported(format!(
                    "unsupported video codec: {other}"
                )))
            }
        }

        if effective_codec == "vp9" {
            args.extend([
                "-c:a".into(),
                "libopus".into(),
                "-b:a".into(),
                "128k".into(),
            ]);
        } else {
            args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "160k".into()]);
        }
        args.extend(["-movflags".into(), "+faststart".into()]);
        args.push(output.to_string_lossy().to_string());

        Self::run_ffmpeg(ctx, ffmpeg, args, duration, "encoding")?;
        Ok(vec![output])
    }

    fn video_compress(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        ffprobe: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let level = job.param_str("level").unwrap_or_else(|| "balanced".into());
        let max_height = common::clamp_i64(job, "max_height", 0, 0, 4320);
        // 以源分辨率与码率估算目标码率：H.264 CRF 结合上限码率，避免“压缩后更大”。
        let input = &job.inputs[0];
        let source_bitrate = probe_bitrate(ffprobe, input, &ctx.cancel);
        let crf = match level.as_str() {
            "light" => 21,
            "strong" => 30,
            _ => 26,
        };
        let output = common::out_path(ctx, job, "compressed", "mp4")?;
        let mut args = vec!["-i".to_string(), input.to_string_lossy().to_string()];
        let mut filters = Vec::new();
        if max_height > 0 {
            filters.push(format!("scale=-2:'min({max_height},ih)':flags=lanczos"));
        }
        if !filters.is_empty() {
            args.extend(["-vf".into(), filters.join(",")]);
        }
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            crf.to_string(),
            "-preset".into(),
            "slow".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ]);
        if let Some(bitrate) = source_bitrate {
            let cap = (bitrate as f64
                * match level.as_str() {
                    "light" => 0.8,
                    "strong" => 0.35,
                    _ => 0.55,
                }) as u64;
            args.extend(["-maxrate".into(), format!("{}k", cap.max(200))]);
            args.extend(["-bufsize".into(), format!("{}k", (cap * 2).max(400))]);
            ctx.note(format!(
                "source bitrate ≈ {bitrate} kbps, maxrate = {cap} kbps"
            ));
        }
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "128k".into()]);
        args.extend(["-movflags".into(), "+faststart".into()]);
        args.push(output.to_string_lossy().to_string());

        Self::run_ffmpeg(ctx, ffmpeg, args, duration, "compressing")?;
        Ok(vec![output])
    }

    fn video_trim(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let start = common::clamp_f64(job, "start_secs", 0.0, 0.0, 86_400.0);
        let end = common::clamp_f64(job, "end_secs", 0.0, 0.0, 86_400.0);
        if end > 0.0 && end <= start {
            return Err(EngineError::invalid_input("end must be greater than start"));
        }
        let clip_len = match (duration, end) {
            (_, e) if e > start => e - start,
            (Some(d), _) => (d - start).max(0.0),
            _ => 0.0,
        };
        let input = &job.inputs[0];
        let output = common::out_path(ctx, job, "trim", "mp4")?;
        let mut args = vec![
            "-ss".to_string(),
            format!("{start:.3}"),
            "-i".into(),
            input.to_string_lossy().to_string(),
        ];
        if end > 0.0 {
            args.extend(["-to".into(), format!("{end:.3}")]);
        }
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            "20".into(),
            "-preset".into(),
            "veryfast".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "160k".into(),
            "-movflags".into(),
            "+faststart".into(),
            output.to_string_lossy().to_string(),
        ]);
        let total = if clip_len > 0.0 { Some(clip_len) } else { None };
        Self::run_ffmpeg(ctx, ffmpeg, args, total, "trimming")?;
        Ok(vec![output])
    }

    fn video_merge(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        ffprobe: &Path,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "mp4".into());
        let first = &job.inputs[0];
        let (width, height) = probe_resolution(ffprobe, first, &ctx.cancel)
            .ok_or_else(|| EngineError::invalid_input("cannot read resolution of first video"))?;
        let fps = probe_fps(ffprobe, first, &ctx.cancel).unwrap_or(30.0);

        let mut args: Vec<String> = Vec::new();
        for input in &job.inputs {
            args.extend(["-i".to_string(), input.to_string_lossy().to_string()]);
        }
        let mut filter = String::new();
        let mut labels = Vec::new();
        for idx in 0..job.inputs.len() {
            filter.push_str(&format!(
                "[{idx}:v]scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p[v{idx}];"
            ));
            filter.push_str(&format!(
                "[{idx}:a]aresample=48000,aformat=channel_layouts=stereo[a{idx}];"
            ));
            labels.push(format!("[v{idx}][a{idx}]"));
        }
        filter.push_str(&format!(
            "{}concat=n={}:v=1:a=1[vout][aout]",
            labels.join(""),
            job.inputs.len()
        ));
        args.extend([
            "-filter_complex".into(),
            filter,
            "-map".into(),
            "[vout]".into(),
            "-map".into(),
            "[aout]".into(),
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            "21".into(),
            "-preset".into(),
            "medium".into(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "160k".into(),
        ]);
        let output = common::out_path(ctx, job, "merged", &format)?;
        args.push(output.to_string_lossy().to_string());
        Self::run_ffmpeg(ctx, ffmpeg, args, None, "merging")?;
        Ok(vec![output])
    }

    fn video_to_gif(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let fps = common::clamp_i64(job, "fps", 12, 1, 30);
        let width = common::clamp_i64(job, "width", 480, 64, 1920);
        let start = common::clamp_f64(job, "start_secs", 0.0, 0.0, 86_400.0);
        let clip = common::clamp_f64(job, "duration_secs", 0.0, 0.0, 600.0);
        let input = &job.inputs[0];
        let output = common::out_path(ctx, job, "anim", "gif")?;
        let mut args = vec!["-ss".to_string(), format!("{start:.3}")];
        if clip > 0.0 {
            args.extend(["-t".into(), format!("{clip:.3}")]);
        }
        args.extend(["-i".into(), input.to_string_lossy().to_string()]);
        let filter = format!(
            "fps={fps},scale={width}:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=3"
        );
        args.extend(["-filter_complex".into(), filter]);
        args.push(output.to_string_lossy().to_string());
        let total = if clip > 0.0 { Some(clip) } else { duration };
        Self::run_ffmpeg(ctx, ffmpeg, args, total, "rendering gif")?;
        Ok(vec![output])
    }

    fn audio_from_video(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        self.encode_audio(
            ctx,
            job,
            ffmpeg,
            duration,
            "extracted",
            &job.inputs[0],
            None,
        )
    }

    fn audio_convert(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        self.encode_audio(
            ctx,
            job,
            ffmpeg,
            duration,
            "converted",
            &job.inputs[0],
            None,
        )
    }

    fn audio_trim(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let start = common::clamp_f64(job, "start_secs", 0.0, 0.0, 86_400.0);
        let end = common::clamp_f64(job, "end_secs", 0.0, 0.0, 86_400.0);
        if end > 0.0 && end <= start {
            return Err(EngineError::invalid_input("end must be greater than start"));
        }
        let total = match (duration, end) {
            (_, e) if e > start => Some(e - start),
            (Some(d), _) => Some((d - start).max(0.0)),
            _ => None,
        };
        self.encode_audio(
            ctx,
            job,
            ffmpeg,
            total,
            "trimmed",
            &job.inputs[0],
            Some((start, end)),
        )
    }

    fn audio_merge(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "mp3".into());
        let bitrate = common::clamp_i64(job, "bitrate_kbps", 192, 32, 512);
        if !["mp3", "wav", "flac", "m4a"].contains(&format.as_str()) {
            return Err(EngineError::unsupported(format!(
                "unsupported merge output: {format}"
            )));
        }
        // 过滤图实现：统一采样率/声道后按顺序拼接，避免采样率不一致导致的失败。
        let mut args: Vec<String> = Vec::new();
        for input in &job.inputs {
            args.extend(["-i".to_string(), input.to_string_lossy().to_string()]);
        }
        let mut filter = String::new();
        let mut labels = Vec::new();
        for idx in 0..job.inputs.len() {
            filter.push_str(&format!(
                "[{idx}:a]aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo[a{idx}];"
            ));
            labels.push(format!("[a{idx}]"));
        }
        filter.push_str(&format!(
            "{}concat=n={}:v=0:a=1[aout]",
            labels.join(""),
            job.inputs.len()
        ));
        args.extend([
            "-filter_complex".into(),
            filter,
            "-map".into(),
            "[aout]".into(),
        ]);
        args.extend(Self::audio_codec_args(&format, bitrate, "0", "0"));
        let output = common::out_path(ctx, job, "merged", &format)?;
        args.push(output.to_string_lossy().to_string());
        Self::run_ffmpeg(ctx, ffmpeg, args, None, "merging audio")?;
        Ok(vec![output])
    }

    fn audio_normalize(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let target = job.param_str("target").unwrap_or_else(|| "-16".into());
        let format = job.param_str("format").unwrap_or_else(|| "mp3".into());
        let input = &job.inputs[0];
        let output = common::out_path(ctx, job, "normalized", &format)?;
        let mut args = vec!["-i".to_string(), input.to_string_lossy().to_string()];
        args.extend(["-af".into(), format!("loudnorm=I={target}:TP=-1.5:LRA=11")]);
        args.extend(Self::audio_codec_args(&format, 192, "0", "0"));
        args.push(output.to_string_lossy().to_string());
        Self::run_ffmpeg(ctx, ffmpeg, args, duration, "normalizing")?;
        Ok(vec![output])
    }

    fn encode_audio(
        &self,
        ctx: &ExecContext,
        job: &Job,
        ffmpeg: &Path,
        duration: Option<f64>,
        suffix: &str,
        input: &Path,
        trim: Option<(f64, f64)>,
    ) -> Result<Vec<PathBuf>, EngineError> {
        let format = job.param_str("format").unwrap_or_else(|| "mp3".into());
        let bitrate = common::clamp_i64(job, "bitrate_kbps", 192, 32, 512);
        let sample_rate = job.param_str("sample_rate").unwrap_or_else(|| "0".into());
        let channels = job.param_str("channels").unwrap_or_else(|| "0".into());
        if !["mp3", "wav", "flac", "aac", "m4a", "ogg", "opus"].contains(&format.as_str()) {
            return Err(EngineError::unsupported(format!(
                "unsupported audio format: {format}"
            )));
        }
        let output = common::out_path(ctx, job, suffix, &format)?;
        let mut args = Vec::new();
        if let Some((start, _)) = trim {
            args.extend(["-ss".to_string(), format!("{start:.3}")]);
        }
        args.extend(["-i".to_string(), input.to_string_lossy().to_string()]);
        if let Some((_, end)) = trim {
            if end > 0.0 {
                args.extend(["-to".into(), format!("{end:.3}")]);
            }
        }
        args.push("-vn".into());
        args.extend(Self::audio_codec_args(
            &format,
            bitrate,
            &sample_rate,
            &channels,
        ));
        args.push(output.to_string_lossy().to_string());
        Self::run_ffmpeg(ctx, ffmpeg, args, duration, "encoding audio")?;
        Ok(vec![output])
    }
}

fn probe_bitrate(ffprobe: &Path, input: &Path, cancel: &AtomicBool) -> Option<u64> {
    let args: Vec<String> = vec![
        "-v".into(),
        "error".into(),
        "-select_streams".into(),
        "v:0".into(),
        "-show_entries".into(),
        "stream=bit_rate".into(),
        "-of".into(),
        "default=noprint_wrappers=1:nokey=1".into(),
        input.to_string_lossy().to_string(),
    ];
    let out = util::run_command(
        ffprobe,
        &args,
        RunOptions::new(Duration::from_secs(30), cancel),
    )
    .ok()?;
    let kbps = out.stdout.trim().parse::<u64>().ok()? / 1000;
    if kbps == 0 {
        None
    } else {
        Some(kbps)
    }
}

fn probe_resolution(ffprobe: &Path, input: &Path, cancel: &AtomicBool) -> Option<(i64, i64)> {
    let args: Vec<String> = vec![
        "-v".into(),
        "error".into(),
        "-select_streams".into(),
        "v:0".into(),
        "-show_entries".into(),
        "stream=width,height".into(),
        "-of".into(),
        "csv=s=x:p=0".into(),
        input.to_string_lossy().to_string(),
    ];
    let out = util::run_command(
        ffprobe,
        &args,
        RunOptions::new(Duration::from_secs(30), cancel),
    )
    .ok()?;
    let text = out.stdout.trim().to_string();
    let (w, h) = text.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

fn probe_fps(ffprobe: &Path, input: &Path, cancel: &AtomicBool) -> Option<f64> {
    let args: Vec<String> = vec![
        "-v".into(),
        "error".into(),
        "-select_streams".into(),
        "v:0".into(),
        "-show_entries".into(),
        "stream=r_frame_rate".into(),
        "-of".into(),
        "default=noprint_wrappers=1:nokey=1".into(),
        input.to_string_lossy().to_string(),
    ];
    let out = util::run_command(
        ffprobe,
        &args,
        RunOptions::new(Duration::from_secs(30), cancel),
    )
    .ok()?;
    let text = out.stdout.trim().to_string();
    let (num, den) = text.split_once('/')?;
    let num: f64 = num.parse().ok()?;
    let den: f64 = den.parse().ok()?;
    if den == 0.0 {
        None
    } else {
        Some(num / den)
    }
}
