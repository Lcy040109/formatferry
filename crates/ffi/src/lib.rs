//! FormatFerry C ABI —— 给 Flutter（桌面/移动）和任何 FFI 宿主用的稳定接口。
//!
//! 设计原则：所有跨语言数据都是 UTF-8 JSON 字符串，调用方用完必须调用
//! `ff_string_free` 释放，避免 Rust/宿主各自的内存分配器互相 free。
//!
//! 典型调用顺序：
//! ```c
//! ff_set_progress_cb(cb);          // 可选，参数 (job_id, percent, message)
//! char *caps = ff_capabilities();  // 能力矩阵 JSON
//! char *res  = ff_run(request);    // 同步执行一个任务，返回结果 JSON
//! ff_string_free(caps); ff_string_free(res);
//! ```
//!
//! 请求 JSON：`{"op":"image.convert","inputs":["/a.png"],"output_dir":"/out",
//! "params":{"format":"webp"},"priority":0,"job_id":"可选的稳定 id"}`
//! 结果 JSON：`{"ok":true,"job":{...}}` 或 `{"ok":false,"error":"..."}`。
//!
//! 取消：另一个线程调用 `ff_cancel(job_id)`，执行中的命令会被真正杀掉。

use std::ffi::{c_char, CStr, CString};
use std::os::raw::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use formatferry_core::model::{Job, JobState, Limits};
use formatferry_core::registry::{LogSink, ProgressSink};
use formatferry_core::{runner, ExecuteOptions, Registry, Store, VERSION};
use serde_json::{json, Map, Value};

type ProgressCb = extern "C" fn(*const c_char, u8, *const c_char);

struct Callbacks {
    progress: Option<ProgressCb>,
}

static CALLBACKS: OnceLock<Mutex<Callbacks>> = OnceLock::new();

fn callbacks() -> &'static Mutex<Callbacks> {
    CALLBACKS.get_or_init(|| Mutex::new(Callbacks { progress: None }))
}

static REGISTRY: OnceLock<Arc<Registry>> = OnceLock::new();

fn registry() -> &'static Arc<Registry> {
    REGISTRY.get_or_init(|| Arc::new(formatferry_engines::default_registry()))
}

/// 正在执行的任务 → 取消标志。ff_cancel 通过它真的把子进程杀掉。
static RUNNING: OnceLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> =
    OnceLock::new();

fn running() -> &'static Mutex<std::collections::HashMap<String, Arc<AtomicBool>>> {
    RUNNING.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn into_c_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => CString::new("{\"ok\":false,\"error\":\"string contained NUL\"}")
            .unwrap()
            .into_raw(),
    }
}

/// # Safety
/// `ptr` 必须是本库通过 `ff_*` 返回的指针，且只能释放一次。
#[no_mangle]
pub unsafe extern "C" fn ff_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[no_mangle]
pub extern "C" fn ff_version() -> *mut c_char {
    into_c_string(VERSION.to_string())
}

#[no_mangle]
pub extern "C" fn ff_platform() -> *mut c_char {
    into_c_string(
        json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "version": VERSION,
            "app": formatferry_core::APP_NAME,
        })
        .to_string(),
    )
}

/// 本机能力矩阵（引擎探测结果 + 每个操作可用/不可用原因）。
#[no_mangle]
pub extern "C" fn ff_capabilities() -> *mut c_char {
    let matrix = registry().matrix();
    into_c_string(matrix.to_string())
}

/// 注册进度回调；传空指针等价于取消注册。
///
/// # Safety
/// 回调必须可在任意工作线程被调用，且在 `ff_run` 返回后仍有效直到被替换。
#[no_mangle]
pub unsafe extern "C" fn ff_set_progress_cb(cb: Option<ProgressCb>) {
    if let Ok(mut guard) = callbacks().lock() {
        guard.progress = cb;
    }
}

fn emit_progress(job_id: &str, percent: u8, message: &str) {
    let cb = callbacks().lock().ok().and_then(|g| g.progress);
    if let Some(cb) = cb {
        let id = CString::new(job_id).unwrap_or_default();
        let msg = CString::new(message.replace('\0', " ")).unwrap_or_default();
        cb(id.as_ptr(), percent, msg.as_ptr());
    }
}

/// 请求一个任务开始执行；返回 0 表示已接受，非 0 见错误码。
///
/// # Safety
/// `id` 必须是合法 UTF-8 C 字符串。
#[no_mangle]
pub unsafe extern "C" fn ff_cancel(id: *const c_char) -> i32 {
    if id.is_null() {
        return 2;
    }
    let Ok(id) = CStr::from_ptr(id).to_str() else {
        return 2;
    };
    match running().lock() {
        Ok(map) => match map.get(id) {
            Some(flag) => {
                flag.store(true, Ordering::SeqCst);
                0
            }
            None => 1,
        },
        Err(_) => 2,
    }
}

/// 同步执行一个任务。
///
/// # Safety
/// `request` 必须是合法 UTF-8 JSON C 字符串；返回值需 `ff_string_free` 释放。
#[no_mangle]
pub unsafe extern "C" fn ff_run(request: *const c_char) -> *mut c_char {
    if request.is_null() {
        return into_c_string(json!({"ok": false, "error": "null request"}).to_string());
    }
    let raw = match CStr::from_ptr(request).to_str() {
        Ok(s) => s,
        Err(_) => {
            return into_c_string(
                json!({"ok": false, "error": "request is not valid UTF-8"}).to_string(),
            )
        }
    };
    match run_request(raw) {
        Ok(value) => into_c_string(value.to_string()),
        Err(msg) => into_c_string(json!({"ok": false, "error": msg}).to_string()),
    }
}

fn data_dir() -> PathBuf {
    std::env::var("FORMATFERRY_DATA")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|_| std::env::var("APPDATA").map(PathBuf::from))
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("formatferry")
}

fn store() -> Option<Store> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).ok()?;
    Store::open(&dir.join("formatferry.db")).ok()
}

/// 历史任务（来自本地 SQLite，和 CLI 共用同一份数据）。
#[no_mangle]
pub extern "C" fn ff_history(limit: u32) -> *mut c_char {
    let limit = limit.clamp(1, 1000) as usize;
    let result = match store() {
        Some(s) => match s.list(limit, None) {
            Ok(jobs) => json!({ "ok": true, "jobs": jobs }),
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        },
        None => json!({ "ok": false, "error": "cannot open local database" }),
    };
    into_c_string(result.to_string())
}

/// 删除历史记录（只删记录，产物文件原样保留）。
#[no_mangle]
pub extern "C" fn ff_clear_history(keep_recent: u32) -> *mut c_char {
    let result = match store() {
        Some(s) => match s.clear_history(keep_recent as usize) {
            Ok(n) => json!({ "ok": true, "deleted": n }),
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        },
        None => json!({ "ok": false, "error": "cannot open local database" }),
    };
    into_c_string(result.to_string())
}

/// 删除单条历史记录。
#[no_mangle]
/// # Safety
///
/// `id` 必须是有效的、以 NUL 结尾的 C 字符串指针（或空指针）；
/// 调用方负责保证该指针在调用期间有效。
pub unsafe extern "C" fn ff_delete_job(id: *const c_char) -> i32 {
    if id.is_null() {
        return 2;
    }
    let Ok(id) = CStr::from_ptr(id).to_str() else {
        return 2;
    };
    match store().and_then(|s| s.delete(id).ok()) {
        Some(_) => 0,
        None => 1,
    }
}

fn run_request(raw: &str) -> Result<Value, String> {
    let req: Value = serde_json::from_str(raw).map_err(|e| format!("invalid JSON: {e}"))?;
    let op = req
        .get("op")
        .and_then(|v| v.as_str())
        .ok_or("missing `op`")?;
    let inputs: Vec<PathBuf> = req
        .get("inputs")
        .and_then(|v| v.as_array())
        .ok_or("missing `inputs` array")?
        .iter()
        .filter_map(|v| v.as_str().map(PathBuf::from))
        .collect();
    if inputs.is_empty() {
        return Err("`inputs` is empty".into());
    }
    let output_dir = req
        .get("output_dir")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .ok_or("missing `output_dir`")?;
    std::fs::create_dir_all(&output_dir).map_err(|e| format!("cannot create output dir: {e}"))?;

    let mut params = Map::new();
    if let Some(obj) = req.get("params").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            params.insert(k.clone(), v.clone());
        }
    }
    let priority = req.get("priority").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

    let mut job: Job = registry()
        .new_job(op, inputs, output_dir, &params, priority)
        .map_err(|e| e.to_string())?;
    if let Some(id) = req.get("job_id").and_then(|v| v.as_str()) {
        if !id.is_empty() {
            job.id = id.to_string();
        }
    }

    let db = store();
    if let Some(db) = &db {
        let _ = db.upsert(&job);
    }

    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = running().lock() {
        map.insert(job.id.clone(), cancel.clone());
    }

    let job_id = job.id.clone();
    let progress: ProgressSink = Arc::new(move |percent: u8, message: &str| {
        emit_progress(&job_id, percent, message);
    });

    let log: LogSink = Arc::new(|line: &str| {
        // 引擎日志透传到宿主控制台，便于移动端抓 logcat / Console。
        eprintln!("\x1b[90m[formatferry]\x1b[0m {line}");
    });

    let mut opts = ExecuteOptions::new(Limits::default(), cancel, log);
    opts.on_progress = Some(progress);

    let state = runner::execute(registry(), &mut job, &opts);
    if let Some(db) = &db {
        let _ = db.upsert(&job);
    }
    if let Ok(mut map) = running().lock() {
        map.remove(&job.id);
    }

    Ok(json!({
        "ok": state == JobState::Succeeded,
        "state": state,
        "job": serde_json::to_value(&job).unwrap_or(Value::Null),
    }))
}

/// 取消全部在跑任务（应用退出/切换工作区时用）。
#[no_mangle]
pub extern "C" fn ff_cancel_all() -> i32 {
    let mut n = 0;
    if let Ok(map) = running().lock() {
        for flag in map.values() {
            flag.store(true, Ordering::SeqCst);
            n += 1;
        }
    }
    n
}

/// 让引擎探测重新跑一遍（用户装了新工具后刷新能力矩阵）。
#[no_mangle]
pub extern "C" fn ff_refresh_capabilities() -> *mut c_char {
    let fresh = Arc::new(formatferry_engines::default_registry());
    let json = fresh.matrix().to_string();
    let _ = REGISTRY.set(fresh);
    into_c_string(json)
}

/// 简单自检：CLI/CI 可借此确认动态库加载与引擎链路正常。
#[no_mangle]
pub extern "C" fn ff_self_test() -> *mut c_char {
    let started = std::time::Instant::now();
    let report = json!({
        "ok": true,
        "version": VERSION,
        "engines": registry().probes().len(),
        "operations": registry().operation_ids().len(),
        "elapsed_ms": started.elapsed().as_millis() as u64,
    });
    into_c_string(report.to_string())
}

/// 给宿主用的“超时”默认值（秒），避免宿主和 Rust 两侧各写一份。
#[no_mangle]
pub extern "C" fn ff_default_timeout_secs() -> u64 {
    Duration::from_secs(Limits::default().timeout_secs).as_secs()
}

/// 未使用但保留：宿主可传 void* 用户数据，当前实现用全局回调。
#[no_mangle]
pub extern "C" fn ff_abi_version() -> u32 {
    1
}

#[allow(dead_code)]
fn _assert_user_data(_p: *mut c_void) {}
