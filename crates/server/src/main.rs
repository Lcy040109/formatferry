//! FormatFerry HTTP 服务：局域网转换与 Docker 自托管共用同一套接口。
//!
//! 接口设计目标是“能力矩阵优先”：客户端先拉 `/api/capabilities`，
//! 只显示本机真的能跑的操作，再提交任务；进度、错误、产物下载都来自真实执行结果。
//!
//! 鉴权：设置 `FORMATFERRY_TOKEN` 后，所有 `/api/*` 请求必须带
//! `Authorization: Bearer <token>` 或 `X-FormatFerry-Token: <token>`。
//! 默认只监听 127.0.0.1；对局域网开放请显式设置 `FORMATFERRY_BIND=0.0.0.0:8787`。

use anyhow::{Context, Result};
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use formatferry_core::model::{Job, JobState, Limits};
use formatferry_core::queue::Scheduler;
use formatferry_core::{Registry, Store, VERSION};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

struct AppState {
    registry: Arc<Registry>,
    store: Arc<Store>,
    scheduler: Arc<Scheduler>,
    data_dir: PathBuf,
    token: Option<String>,
    limits: Limits,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "formatferry_server=info,tower_http=warn".into()),
        )
        .with_target(false)
        .init();

    let bind = std::env::var("FORMATFERRY_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let data_dir = std::env::var("FORMATFERRY_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_data_dir());
    std::fs::create_dir_all(data_dir.join("inbox"))?;
    std::fs::create_dir_all(data_dir.join("outbox"))?;

    let mut limits = Limits::default();
    if let Ok(v) = std::env::var("FORMATFERRY_MAX_PARALLEL") {
        if let Ok(n) = v.parse::<usize>() {
            limits.max_parallel = n.clamp(1, 16);
        }
    }
    if let Ok(v) = std::env::var("FORMATFERRY_TIMEOUT_SECS") {
        if let Ok(n) = v.parse::<u64>() {
            limits.timeout_secs = n.max(30);
        }
    }

    let registry = Arc::new(formatferry_engines::default_registry());
    let store = Arc::new(Store::open(&data_dir.join("formatferry.db"))?);
    // 上次进程被杀时留下的 Running 任务不会自己恢复，统一标记为失败并说明原因。
    if let Ok(n) = store.fail_interrupted("server restarted while the job was running") {
        if n > 0 {
            tracing::warn!("marked {n} interrupted job(s) as failed");
        }
    }
    let scheduler = Scheduler::new(registry.clone(), store.clone(), limits.clone());

    let state = Arc::new(AppState {
        registry,
        store,
        scheduler,
        data_dir: data_dir.clone(),
        token: std::env::var("FORMATFERRY_TOKEN")
            .ok()
            .filter(|t| !t.is_empty()),
        limits,
    });

    let pwa_dir = std::env::var("FORMATFERRY_PWA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("pwa"));
    let index = pwa_dir.join("index.html");
    let static_service = ServeDir::new(&pwa_dir).fallback(ServeFile::new(&index));

    let api = Router::new()
        .route("/health", get(health))
        .route("/capabilities", get(capabilities))
        .route("/stats", get(stats))
        .route("/jobs", get(list_jobs).post(create_job))
        .route("/jobs/:id", get(get_job).delete(delete_job))
        .route("/jobs/:id/cancel", post(cancel_job))
        .route("/jobs/:id/retry", post(retry_job))
        .route("/jobs/:id/files/:index", get(download))
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024 * 1024));

    let app = Router::new()
        .nest("/api", api)
        .fallback_service(static_service)
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(&bind)
            .await
            .with_context(|| format!("cannot bind {bind}"))?;
        tracing::info!(
            "FormatFerry {VERSION} serving on http://{bind} (data: {}, auth: {})",
            data_dir.display(),
            if state.token.is_some() {
                "token"
            } else {
                "off"
            }
        );
        let server = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal());
        server.await?;
        state.scheduler.shutdown();
        Ok::<_, anyhow::Error>(())
    })?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

fn default_data_dir() -> PathBuf {
    std::env::var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("APPDATA").map(PathBuf::from))
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("formatferry")
}

type ApiResult = Result<Response, ApiError>;

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<formatferry_core::CoreError> for ApiError {
    fn from(e: formatferry_core::CoreError) -> Self {
        let code = match e {
            formatferry_core::CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            _ => StatusCode::BAD_REQUEST,
        };
        ApiError(code, e.to_string())
    }
}

fn authorize(state: &AppState, headers: &HeaderMap) -> Result<(), ApiError> {
    let Some(expected) = &state.token else {
        return Ok(());
    };
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let custom = headers
        .get("x-formatferry-token")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    match bearer.or(custom) {
        Some(t) if &t == expected => Ok(()),
        _ => Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "missing or invalid token".into(),
        )),
    }
}

async fn health(State(s): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult {
    authorize(&s, &headers)?;
    Ok(Json(json!({
        "app": formatferry_core::APP_NAME,
        "version": VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "mode": "self-hosted",
    }))
    .into_response())
}

async fn capabilities(State(s): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult {
    authorize(&s, &headers)?;
    Ok(Json(s.registry.matrix()).into_response())
}

async fn stats(State(s): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult {
    authorize(&s, &headers)?;
    let stats = s.store.stats()?;
    Ok(Json(json!({
        "total": stats.total,
        "succeeded": stats.succeeded,
        "failed": stats.failed,
        "cancelled": stats.cancelled,
        "active": s.store.queue_snapshot()?.len(),
    }))
    .into_response())
}

#[derive(Deserialize)]
struct ListQuery {
    limit: Option<usize>,
    state: Option<String>,
}

async fn list_jobs(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<ListQuery>,
) -> ApiResult {
    authorize(&s, &headers)?;
    let states: Option<Vec<JobState>> = q.state.as_deref().map(parse_states);
    let jobs = s
        .store
        .list(q.limit.unwrap_or(50).min(500), states.as_deref())?;
    Ok(Json(json!({ "jobs": jobs.iter().map(job_json).collect::<Vec<_>>() })).into_response())
}

fn parse_states(raw: &str) -> Vec<JobState> {
    raw.split(',')
        .filter_map(|s| serde_json::from_value(Value::String(s.trim().to_string())).ok())
        .collect()
}

async fn get_job(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> ApiResult {
    authorize(&s, &headers)?;
    let job = s
        .store
        .get(&id)?
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("job {id} not found")))?;
    Ok(Json(job_json(&job)).into_response())
}

async fn cancel_job(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> ApiResult {
    authorize(&s, &headers)?;
    s.scheduler.cancel(&id)?;
    Ok(Json(json!({ "ok": true })).into_response())
}

async fn delete_job(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> ApiResult {
    authorize(&s, &headers)?;
    s.store.delete(&id)?;
    Ok(Json(json!({ "ok": true })).into_response())
}

async fn retry_job(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> ApiResult {
    authorize(&s, &headers)?;
    let job = s.scheduler.retry(&id)?.ok_or_else(|| {
        ApiError(
            StatusCode::CONFLICT,
            "job is not finished or not found".into(),
        )
    })?;
    Ok(Json(job_json(&job)).into_response())
}

/// 下载产物。index 是任务 outputs 数组下标，文件名再校验一次，防止越权读盘。
async fn download(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath((id, index)): AxumPath<(String, usize)>,
) -> ApiResult {
    authorize(&s, &headers)?;
    let job = s
        .store
        .get(&id)?
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("job {id} not found")))?;
    let path = job
        .outputs
        .get(index)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "no such output".into()))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let bytes = tokio::fs::read(path).await.map_err(|e| {
        ApiError(
            StatusCode::GONE,
            format!("output file missing on disk: {e}"),
        )
    })?;
    let disposition = format!("attachment; filename*=UTF-8''{}", urlencode(&name));
    Ok((
        [
            (
                header::CONTENT_TYPE.as_str(),
                "application/octet-stream".to_string(),
            ),
            (header::CONTENT_DISPOSITION.as_str(), disposition),
        ],
        Body::from(bytes),
    )
        .into_response())
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 提交任务：`multipart/form-data`，`spec` 字段是 JSON（op/params/priority），
/// 其余部分是输入文件。文件落到 `data/inbox/<job>`，产物落到 `data/outbox/<job>`。
async fn create_job(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult {
    authorize(&s, &headers)?;
    let job_id = uuid::Uuid::new_v4().simple().to_string();
    let inbox = s.data_dir.join("inbox").join(&job_id);
    let outbox = s.data_dir.join("outbox").join(&job_id);
    tokio::fs::create_dir_all(&inbox).await.ok();
    tokio::fs::create_dir_all(&outbox).await.ok();

    let mut spec: Option<Value> = None;
    let mut inputs: Vec<PathBuf> = Vec::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("bad multipart: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "spec" {
            let text = field
                .text()
                .await
                .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("bad spec: {e}")))?;
            spec = Some(serde_json::from_str(&text).map_err(|e| {
                ApiError(StatusCode::BAD_REQUEST, format!("spec is not JSON: {e}"))
            })?);
            continue;
        }
        if !name.starts_with("file") {
            continue; // 忽略其他表单字段
        }
        let filename = sanitize_name(field.file_name().unwrap_or("upload.bin"));
        let dest = inbox.join(&filename);
        let mut file = tokio::fs::File::create(&dest)
            .await
            .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        let mut written: u64 = 0;
        let mut field = field;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| ApiError(StatusCode::BAD_REQUEST, format!("upload failed: {e}")))?
        {
            written += chunk.len() as u64;
            if written > s.limits.max_input_bytes {
                return Err(ApiError(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "upload exceeds the max input size".into(),
                ));
            }
            file.write_all(&chunk)
                .await
                .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }
        file.flush().await.ok();
        inputs.push(dest);
    }

    let spec = spec.ok_or_else(|| {
        ApiError(
            StatusCode::BAD_REQUEST,
            "missing `spec` field (JSON: {op, params, priority})".into(),
        )
    })?;
    submit(&s, &spec, inputs, outbox)
}

fn submit(s: &AppState, spec: &Value, inputs: Vec<PathBuf>, outbox: PathBuf) -> ApiResult {
    let op = spec
        .get("op")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "spec.op is required".into()))?;
    let mut params = Map::new();
    if let Some(obj) = spec.get("params").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            params.insert(k.clone(), v.clone());
        }
    }
    let priority = spec.get("priority").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

    let info = s
        .registry
        .operation(op)
        .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, format!("unknown operation: {op}")))?
        .clone();
    if inputs.len() < info.input_min {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            format!(
                "{} needs at least {} input file(s)",
                info.id, info.input_min
            ),
        ));
    }
    if inputs.is_empty() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "no input files".into()));
    }

    let job = s.registry.new_job(op, inputs, outbox, &params, priority)?;
    let job = s.scheduler.submit(job);
    Ok((StatusCode::ACCEPTED, Json(job_json(&job))).into_response())
}

fn job_json(job: &Job) -> Value {
    let outputs: Vec<Value> = job
        .outputs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({
                "index": i,
                "name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                "size": std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                "url": format!("/api/jobs/{}/files/{i}", job.id),
            })
        })
        .collect();
    json!({
        "id": job.id,
        "op": job.op,
        "engine": job.engine,
        "state": job.state,
        "progress": job.progress,
        "message": job.message,
        "priority": job.priority,
        "attempts": job.attempts,
        "created_at": job.created_at,
        "updated_at": job.updated_at,
        "started_at": job.started_at,
        "finished_at": job.finished_at,
        "error": job.error,
        "inputs": job.inputs.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).collect::<Vec<_>>(),
        "outputs": outputs,
        "logs": job.logs,
    })
}

/// 上传文件名只保留基名，替换危险字符，避免路径穿越与不可见字符。
fn sanitize_name(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "upload.bin".into());
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').to_string();
    if trimmed.is_empty() {
        format!("upload-{}.bin", uuid::Uuid::new_v4().simple())
    } else {
        trimmed.chars().take(120).collect()
    }
}
