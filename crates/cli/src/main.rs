//! formatferry CLI —— 开发自测、批处理、以及无界面环境下的转换入口。
//!
//! 它和桌面/移动端走的是完全相同的核心层与引擎，不存在“演示专用代码路径”。

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use formatferry_core::model::{Job, JobState, Limits};
use formatferry_core::registry::LogSink;
use formatferry_core::{runner, Store, VERSION};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "formatferry", version = VERSION, about = "FormatFerry — offline-first file conversion")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 打印本机引擎与能力矩阵
    Probe {
        #[arg(long)]
        json: bool,
    },
    /// 列出全部操作（含不可用项与原因）
    Ops {
        #[arg(long)]
        category: Option<String>,
    },
    /// 执行一次转换
    Convert {
        #[arg(long)]
        op: String,
        #[arg(long = "in", required = true)]
        inputs: Vec<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        /// k=v 形式的参数，可重复
        #[arg(long = "param", value_parser = parse_kv)]
        params: Vec<(String, Value)>,
        #[arg(long, default_value_t = 0)]
        priority: i32,
    },
    /// 按 JSON 清单批量执行
    Batch { manifest: PathBuf },
    /// 查看历史任务
    History {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}

fn parse_kv(raw: &str) -> Result<(String, Value), String> {
    let (k, v) = raw
        .split_once('=')
        .ok_or_else(|| format!("expected key=value, got {raw}"))?;
    let value = if let Ok(n) = v.parse::<i64>() {
        Value::from(n)
    } else if let Ok(b) = v.parse::<bool>() {
        Value::from(b)
    } else if let Ok(f) = v.parse::<f64>() {
        Value::from(f)
    } else {
        Value::from(v)
    };
    Ok((k.to_string(), value))
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "formatferry=warn".into()),
        )
        .with_target(false)
        .init();
    let cli = Cli::parse();
    match cli.command {
        Command::Probe { json } => probe(json),
        Command::Ops { category } => ops(category),
        Command::Convert {
            op,
            inputs,
            out,
            params,
            priority,
        } => convert(&op, inputs, out, params, priority),
        Command::Batch { manifest } => batch(&manifest),
        Command::History { limit } => history(limit),
    }
}

fn probe(json_out: bool) -> Result<()> {
    let registry = formatferry_engines::default_registry();
    let matrix = registry.matrix();
    if json_out {
        println!("{}", serde_json::to_string_pretty(&matrix)?);
        return Ok(());
    }
    println!(
        "FormatFerry {VERSION} on {}/{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("{:<14} {:<10} DETAIL", "ENGINE", "STATUS");
    if let Some(engines) = matrix["engines"].as_array() {
        for engine in engines {
            let id = engine["id"].as_str().unwrap_or("?");
            let ok = engine["available"].as_bool().unwrap_or(false);
            let detail = engine["version"]
                .as_str()
                .or_else(|| engine["reason_en"].as_str())
                .unwrap_or("-");
            println!(
                "{:<14} {:<10} {}",
                id,
                if ok { "ready" } else { "missing" },
                detail
            );
        }
    }
    let counts = &matrix["counts"];
    println!(
        "\noperations: {} total, {} available, {} unavailable",
        counts["operations"], counts["available"], counts["unavailable"]
    );
    Ok(())
}

fn ops(category: Option<String>) -> Result<()> {
    let registry = formatferry_engines::default_registry();
    println!(
        "{:<28} {:<10} {:<10} OUT",
        "OPERATION", "CATEGORY", "STATUS"
    );
    for cap in registry.capabilities() {
        if let Some(filter) = &category {
            if cap.operation.category.as_str() != filter {
                continue;
            }
        }
        let status = match &cap.availability {
            formatferry_core::model::Availability::Available => "ready".to_string(),
            formatferry_core::model::Availability::ToolMissing { tool, .. } => format!("no:{tool}"),
            formatferry_core::model::Availability::Planned { .. } => "planned".into(),
            formatferry_core::model::Availability::PlatformUnsupported { .. } => {
                "unsupported".into()
            }
        };
        println!(
            "{:<28} {:<10} {:<10} .{}",
            cap.operation.id,
            cap.operation.category.as_str(),
            status,
            cap.operation.output_ext
        );
    }
    Ok(())
}

fn build_job(
    registry: &formatferry_core::Registry,
    op: &str,
    inputs: Vec<PathBuf>,
    out: PathBuf,
    params: Vec<(String, Value)>,
    priority: i32,
) -> Result<Job> {
    let info = registry
        .operation(op)
        .with_context(|| format!("unknown operation: {op}"))?
        .clone();
    let mut map = Map::new();
    for spec in &info.param_specs {
        map.insert(spec.name.clone(), spec.default.clone());
    }
    for (k, v) in params {
        if !info.param_specs.iter().any(|s| s.name == k) {
            bail!("operation {op} has no parameter `{k}`");
        }
        map.insert(k, v);
    }
    Ok(Job::new(&info, inputs, out, map, priority))
}

fn convert(
    op: &str,
    inputs: Vec<PathBuf>,
    out: PathBuf,
    params: Vec<(String, Value)>,
    priority: i32,
) -> Result<()> {
    std::fs::create_dir_all(&out)?;
    let registry = formatferry_engines::default_registry();
    let mut job = build_job(&registry, op, inputs, out, params, priority)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let log: LogSink = Arc::new(|line: &str| println!("  · {line}"));
    let progress: formatferry_core::registry::ProgressSink = Arc::new(|pct, msg| {
        println!("[{pct:>3}%] {msg}");
    });
    let mut opts = runner::ExecuteOptions::new(Limits::default(), cancel, log);
    opts.on_progress = Some(progress);
    let state = runner::execute(&registry, &mut job, &opts);
    println!("\njob {} -> {:?}", job.id, state);
    for output in &job.outputs {
        println!(
            "  output: {} ({} bytes)",
            output.display(),
            std::fs::metadata(output).map(|m| m.len()).unwrap_or(0)
        );
    }
    if state != JobState::Succeeded {
        if let Some(err) = &job.error {
            eprintln!("{err}");
        }
        std::process::exit(2);
    }
    Ok(())
}

fn batch(manifest: &PathBuf) -> Result<()> {
    let raw = std::fs::read_to_string(manifest)?;
    let data: Value = serde_json::from_str(&raw)?;
    let jobs = data
        .get("jobs")
        .and_then(|j| j.as_array())
        .context("manifest must contain a `jobs` array")?
        .clone();
    let registry = Arc::new(formatferry_engines::default_registry());
    let store = Arc::new(Store::open_in_memory()?);
    let scheduler =
        formatferry_core::queue::Scheduler::new(registry.clone(), store.clone(), Limits::default());
    scheduler.set_event_sink(Arc::new(|job: &Job| {
        println!(
            "[{:<9}] {:>3}% {} {}",
            job.state.as_str(),
            job.progress,
            job.op,
            job.message
        );
    }));

    let mut ids = Vec::new();
    for entry in &jobs {
        let op = entry["op"].as_str().context("job.op is required")?;
        let inputs: Vec<PathBuf> = entry["inputs"]
            .as_array()
            .context("job.inputs is required")?
            .iter()
            .filter_map(|v| v.as_str().map(PathBuf::from))
            .collect();
        let out = PathBuf::from(entry["out"].as_str().context("job.out is required")?);
        std::fs::create_dir_all(&out)?;
        let mut params = Vec::new();
        if let Some(obj) = entry.get("params").and_then(|p| p.as_object()) {
            for (k, v) in obj {
                params.push((k.clone(), v.clone()));
            }
        }
        let priority = entry["priority"].as_i64().unwrap_or(0) as i32;
        let job = build_job(&registry, op, inputs, out, params, priority)?;
        ids.push(scheduler.submit(job).id);
    }

    if !scheduler.wait_idle(Duration::from_secs(3600)) {
        bail!("batch did not finish within one hour");
    }
    let mut failures = 0;
    for id in &ids {
        if let Some(job) = store.get(id)? {
            println!(
                "{} {:?} {}",
                job.id,
                job.state,
                job.error.unwrap_or_default()
            );
            if job.state != JobState::Succeeded {
                failures += 1;
            }
        }
    }
    println!("\n{} job(s), {} failure(s)", ids.len(), failures);
    if failures > 0 {
        std::process::exit(2);
    }
    Ok(())
}

fn history(limit: usize) -> Result<()> {
    let data_dir = dirs_data();
    let store = Store::open(&data_dir.join("formatferry.db"))?;
    for job in store.list(limit, None)? {
        println!(
            "{} {:<9} {:>3}% {:<24} {}",
            job.created_at,
            job.state.as_str(),
            job.progress,
            job.op,
            job.message
        );
    }
    let stats = store.stats()?;
    println!(
        "\n{} total / {} ok / {} failed / {} cancelled",
        stats.total, stats.succeeded, stats.failed, stats.cancelled
    );
    Ok(())
}

fn dirs_data() -> PathBuf {
    let base = std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("APPDATA").map(PathBuf::from))
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("formatferry")
}

#[allow(dead_code)]
fn summary(job: &Job) -> Value {
    json!({
        "id": job.id,
        "state": job.state,
        "outputs": job.outputs,
        "error": job.error,
    })
}
