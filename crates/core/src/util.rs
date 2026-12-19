//! 外部工具定位与子进程执行。
//!
//! 安全要点：
//! * 只使用 `Command::new(program).args(...)`，不经过 shell，杜绝参数注入。
//! * 子进程有硬超时与取消轮询，超时/取消都会 `kill` 并回收，不留僵尸。
//! * stdout/stderr 由独立线程持续读取，避免管道写满造成的死锁，并让进度回调真正实时。

use crate::error::{EngineError, EngineErrorKind};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type OutputCallback = Arc<dyn Fn(&str) + Send + Sync>;

/// 工具搜索顺序：显式配置 > PATH > 常见安装目录。
/// `FORMATFERRY_TOOLS_DIR` 可指向随应用分发的 sidecar 目录（多个用 `;` 或 `:` 分隔）。
pub fn tool_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(raw) = std::env::var("FORMATFERRY_TOOLS_DIR") {
        for part in raw.split([';', ':']) {
            let part = part.trim();
            if !part.is_empty() {
                dirs.push(PathBuf::from(part));
            }
        }
    }
    dirs
}

fn exe_names(tool: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        vec![format!("{tool}.exe"), tool.to_string()]
    }
    #[cfg(not(windows))]
    {
        vec![tool.to_string()]
    }
}

/// 在配置目录与 PATH 中查找工具，返回绝对路径。
pub fn find_tool(tool: &str) -> Option<PathBuf> {
    for dir in tool_dirs() {
        for name in exe_names(tool) {
            let candidate = dir.join(&name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in exe_names(tool) {
                let candidate = dir.join(&name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    #[cfg(windows)]
    {
        let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let guesses = [
            format!(r"{pf}\ffmpeg\bin\{tool}.exe"),
            format!(r"{pf}\ImageMagick-7.1.1-Q16-HDRI\{tool}.exe"),
            format!(r"{pf}\LibreOffice\program\{tool}.exe"),
            format!(r"{pf}\Tesseract-OCR\{tool}.exe"),
            format!(r"{pf}\7-Zip\{tool}.exe"),
        ];
        for g in guesses.iter() {
            let p = PathBuf::from(g);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    #[cfg(not(windows))]
    {
        for dir in [
            "/usr/local/bin",
            "/usr/bin",
            "/bin",
            "/opt/homebrew/bin",
            "/snap/bin",
        ] {
            for name in exe_names(tool) {
                let candidate = PathBuf::from(dir).join(&name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

pub fn require_tool(tool: &str) -> Result<PathBuf, EngineError> {
    find_tool(tool).ok_or_else(|| EngineError::tool_missing(tool))
}

/// 读取工具版本首行（用于能力矩阵展示）。失败返回 None，不视为不可用。
pub fn tool_version(tool: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(tool);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let out = cmd.output().ok()?;
    let text = if out.stdout.is_empty() {
        String::from_utf8_lossy(&out.stderr).to_string()
    } else {
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    let line = text.lines().map(|l| l.trim()).find(|l| !l.is_empty())?;
    Some(extract_version(line).unwrap_or_else(|| line.chars().take(160).collect()))
}

/// 从 `--version` 的整行输出里挑出第一个版本号（`4.4.2`、`7.3.7.2`、`6.9.11`）。
/// 引擎探测只关心版本数字，把整行版权声明展示给用户既丑也没用。
pub fn extract_version(line: &str) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            let mut dots = 0;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                if chars[i] == '.' {
                    dots += 1;
                }
                i += 1;
            }
            let candidate: String = chars[start..i].iter().collect();
            let trimmed = candidate.trim_matches('.');
            if dots >= 1 && !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
            continue;
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod version_tests {
    use super::extract_version;

    #[test]
    fn picks_semver_from_noisy_banner() {
        assert_eq!(
            extract_version("ffmpeg version 4.4.2-0ubuntu0.22.04.1 Copyright (c) 2000-2021"),
            Some("4.4.2".into())
        );
        assert_eq!(
            extract_version("Version: ImageMagick 6.9.11-60 Q16 x86_64 2021-01-25"),
            Some("6.9.11".into())
        );
        assert_eq!(
            extract_version("LibreOffice 7.3.7.2 30(Build:2)"),
            Some("7.3.7.2".into())
        );
        assert_eq!(extract_version("tesseract 4.1.1"), Some("4.1.1".into()));
        assert_eq!(extract_version("no digits here"), None);
    }
}

pub struct RunOptions<'a> {
    pub timeout: Duration,
    pub cancel: &'a AtomicBool,
    pub workdir: Option<&'a Path>,
    /// 每次读取到新输出时回调（用于解析真实进度）。
    pub on_output: Option<OutputCallback>,
}

impl<'a> RunOptions<'a> {
    pub fn new(timeout: Duration, cancel: &'a AtomicBool) -> Self {
        RunOptions {
            timeout,
            cancel,
            workdir: None,
            on_output: None,
        }
    }
    pub fn workdir(mut self, dir: &'a Path) -> Self {
        self.workdir = Some(dir);
        self
    }
    pub fn on_output(mut self, f: OutputCallback) -> Self {
        self.on_output = Some(f);
        self
    }
}

pub struct CmdOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub command: String,
}

impl CmdOutput {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }
    pub fn tail(&self, lines: usize) -> String {
        let v: Vec<&str> = self.stderr.lines().collect();
        let start = v.len().saturating_sub(lines);
        v[start..].join("\n")
    }
}

/// 命令行回显（脱敏：用户主目录替换为 `~`）。
pub fn display_command(program: &Path, args: &[String]) -> String {
    let prog = program
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| program.display().to_string());
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok();
    let rendered: Vec<String> = args
        .iter()
        .map(|a| match &home {
            Some(h) if !h.is_empty() && a.contains(h.as_str()) => a.replace(h.as_str(), "~"),
            _ => a.clone(),
        })
        .collect();
    format!("{prog} {}", rendered.join(" "))
}

fn spawn_reader<R: Read + Send + 'static>(
    mut pipe: R,
    buf: Arc<Mutex<Vec<u8>>>,
    cb: Option<OutputCallback>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut guard) = buf.lock() {
                        guard.extend_from_slice(&chunk[..n]);
                        if guard.len() > 4 * 1024 * 1024 {
                            let drop_len = guard.len() - 4 * 1024 * 1024;
                            guard.drain(..drop_len);
                        }
                    }
                    if let Some(f) = cb.as_ref() {
                        f(&String::from_utf8_lossy(&chunk[..n]));
                    }
                }
                Err(_) => break,
            }
        }
    })
}

pub fn run_command(
    program: &Path,
    args: &[String],
    opts: RunOptions<'_>,
) -> Result<CmdOutput, EngineError> {
    let command_text = display_command(program, args);
    let mut cmd = Command::new(program);
    cmd.args(args.iter().map(OsStr::new));
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    if let Some(dir) = opts.workdir {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| EngineError::internal(format!("spawn {command_text}: {e}")))?;

    let stdout_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let stderr_buf = Arc::new(Mutex::new(Vec::<u8>::new()));

    let stderr_thread = child
        .stderr
        .take()
        .map(|p| spawn_reader(p, stderr_buf.clone(), opts.on_output.clone()));
    let stdout_thread = child
        .stdout
        .take()
        .map(|p| spawn_reader(p, stdout_buf.clone(), None));

    let deadline = Instant::now() + opts.timeout;
    let mut timed_out = false;
    let mut cancelled = false;

    loop {
        let status = child
            .try_wait()
            .map_err(|e| EngineError::internal(format!("wait {command_text}: {e}")))?;
        if status.is_some() {
            break;
        }
        if opts.cancel.load(Ordering::SeqCst) {
            cancelled = true;
            let _ = child.kill();
            break;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let status = child.wait().ok();
    if let Some(h) = stderr_thread {
        let _ = h.join();
    }
    if let Some(h) = stdout_thread {
        let _ = h.join();
    }

    let stderr_text = stderr_buf
        .lock()
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default();
    let stdout_text = stdout_buf
        .lock()
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default();

    if cancelled {
        return Err(EngineError::new(
            EngineErrorKind::Cancelled,
            "cancelled by user",
        ));
    }
    if timed_out {
        return Err(EngineError::new(
            EngineErrorKind::Timeout,
            format!("external tool exceeded {}s limit", opts.timeout.as_secs()),
        )
        .with_command(command_text)
        .with_stderr(tail_of(&stderr_text, 12)));
    }

    Ok(CmdOutput {
        code: status.and_then(|s| s.code()),
        stdout: stdout_text,
        stderr: stderr_text,
        command: command_text,
    })
}

fn tail_of(text: &str, lines: usize) -> String {
    let v: Vec<&str> = text.lines().collect();
    let start = v.len().saturating_sub(lines);
    v[start..].join("\n")
}

/// 执行并要求成功；失败时把 stderr 尾部带回错误，便于界面显示真实原因。
pub fn run_checked(
    program: &Path,
    args: &[String],
    opts: RunOptions<'_>,
) -> Result<CmdOutput, EngineError> {
    let out = run_command(program, args, opts)?;
    if !out.success() {
        return Err(EngineError::new(
            EngineErrorKind::ToolFailed,
            format!("{} exited with {:?}", out.command, out.code),
        )
        .with_command(out.command.clone())
        .with_stderr(tail_of(&out.stderr, 12)));
    }
    Ok(out)
}

pub fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut value = n as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{n} B")
    } else {
        format!("{value:.1} {}", UNITS[idx])
    }
}

/// 解析 ffmpeg 的 `-progress` 输出（`key=value` 行），返回已处理秒数与倍速。
pub fn parse_ffmpeg_progress(text: &str) -> Option<(f64, Option<f64>)> {
    let mut out_time_ms = None;
    let mut speed = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("out_time_ms=") {
            if let Ok(n) = v.trim().parse::<u64>() {
                out_time_ms = Some(n as f64 / 1_000_000.0);
            }
        } else if let Some(v) = line.strip_prefix("speed=") {
            speed = v.trim().trim_end_matches('x').parse::<f64>().ok();
        }
    }
    out_time_ms.map(|t| (t, speed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_bytes_readable() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(10 * 1024 * 1024), "10.0 MB");
    }

    #[test]
    fn progress_parser_reads_ffmpeg_keys() {
        let s = "frame=10\nout_time_ms=2500000\nspeed=1.5x\nprogress=continue\n";
        let (t, speed) = parse_ffmpeg_progress(s).unwrap();
        assert!((t - 2.5).abs() < 1e-9);
        assert_eq!(speed, Some(1.5));
    }

    #[test]
    fn command_display_masks_home() {
        let disp = display_command(
            Path::new("/usr/bin/ffmpeg"),
            &["-i".into(), "/root/a.mp4".into()],
        );
        assert!(disp.starts_with("ffmpeg -i"));
    }

    #[test]
    fn run_command_detects_failure() {
        let cancel = AtomicBool::new(false);
        let out = run_checked(
            Path::new("/bin/sh"),
            &["-c".to_string(), "exit 3".to_string()],
            RunOptions::new(Duration::from_secs(5), &cancel),
        );
        assert!(out.is_err());
    }

    #[test]
    fn run_command_captures_stdout() {
        let cancel = AtomicBool::new(false);
        let out = run_checked(
            Path::new("/bin/sh"),
            &["-c".to_string(), "echo hello".to_string()],
            RunOptions::new(Duration::from_secs(5), &cancel),
        )
        .unwrap();
        assert!(out.stdout.contains("hello"));
        assert!(out.success());
    }
}
