# 架构说明

## 分层

```
┌─────────────────────────────────────────────────────────────┐
│ Flutter UI（六端）：设计系统 / i18n / 能力驱动的工具库      │
│   AppState ── ConversionBackend                             │
│                 ├── LocalBackend  → dart:ffi → libformatferry  │
│                 └── HttpBackend   → /api/*  → formatferry-server│
└─────────────────────────────────────────────────────────────┘
                             ↓ 同一份核心
┌─────────────────────────────────────────────────────────────┐
│ formatferry-core                                              │
│  model      OperationInfo / Capability / Job / Limits        │
│  registry   Engine trait + Registry（能力矩阵的唯一来源）    │
│  runner     执行 + 产物校验（verify_outputs）                │
│  guard      魔数嗅探 / 路径穿越 / 压缩炸弹 / 可执行文件拦截   │
│  queue      Scheduler：并发、优先级、取消、重试、崩溃恢复     │
│  store      SQLite（jobs + kv）                              │
│  util       子进程执行、超时、取消、ffmpeg 进度解析           │
└─────────────────────────────────────────────────────────────┘
                             ↓
┌─────────────────────────────────────────────────────────────┐
│ formatferry-engines（插件）                                    │
│  ffmpeg · imagemagick · lopdf/poppler/ghostscript ·          │
│  LibreOffice/Pandoc · zip/tar/7z/unar · tesseract             │
└─────────────────────────────────────────────────────────────┘
```

## 为什么“能力矩阵”是唯一事实来源

`Registry::matrix()` 汇总：

1. 每个引擎 `probe()` 的真实结果（二进制路径、版本、缺失原因）；
2. 每个操作的 `Availability`：`available` / `tool_missing` / `planned` / `platform_unsupported`；
3. 每个操作的参数声明 `ParamSpec`（类型、范围、枚举、默认值）与质量限制说明。

CLI、HTTP、FFI 都直接输出这份矩阵；Flutter 端**不硬编码任何格式列表**，
工具库、转换页的参数表单都是按矩阵动态生成。因此“界面上有的”=“真的能跑的”，
取消某个外部工具后界面会立刻显示 `tool_missing` 而不是运行到一半失败。

## 一次转换的真实路径

1. UI 收集文件与参数 → `AppState.submit()`；
2. 本地模式：`ts_run(json)` → `run_request()`：
   - `Registry::new_job()` 用默认值补齐参数并校验参数名；
   - `Store::upsert()` 先落一条 `Queued`（崩溃后能查到）；
   - `runner::execute()`：
     - `guard::validate_input`（符号链接/空文件/超限/可执行/扩展名伪装）
     - 输入与输出目录 canonicalize（引擎会把 cwd 切到工作目录）
     - 引擎执行，进度实时回调
     - `verify_outputs`：产物必须在输出目录内、存在、非空、不超限、不覆盖输入
   - 结束写回 SQLite（Succeeded/Failed + 错误原文）
3. 进度通过 `NativeCallable` 回到 Dart 主 isolate，界面只渲染收到的真实百分比；
   引擎不分阶段上报时，界面显示不确定进度条，完成校验后才跳到 100%。

## 任务队列

`Scheduler` 用固定大小 worker 线程池：

- 排序：`priority` 降序 + 入队序（同优先级 FIFO）；
- 取消：置任务级 `AtomicBool`，引擎轮询并在子进程层 kill；
- 重试：复制原任务参数生成新 id，历史保留；
- 崩溃恢复：`Store::fail_interrupted()` 把残留 `Queued/Running` 标为失败并写明原因，
  避免界面出现永远转圈的假任务。

## 暂停/恢复

`Engine::resumable()` 默认 `false`。只有引擎真的能断点续做时才会为 `true`；
当前六个引擎全部为 `false`，所以界面上不提供暂停按钮，只提供取消 + 重试，
并明确提示“当前引擎不支持暂停”。

## HTTP 服务

`axum` 单进程服务：

- `GET /api/health`、`/api/capabilities`、`/api/stats`
- `GET/POST /api/jobs`、`GET/DELETE /api/jobs/:id`、`POST /api/jobs/:id/cancel|retry`
- `GET /api/jobs/:id/files/:index` 下载产物
- 静态托管 `FORMATFERRY_PWA_DIR`（默认 `pwa/`），前端与 API 同源，避免 CORS 麻烦

上传文件落在 `data/inbox/<job>/`，产物落在 `data/outbox/<job>/`，文件名做基名化与危险字符替换。
鉴权为可选 Bearer token（`FORMATFERRY_TOKEN`），默认监听 `127.0.0.1`。

## FFI 设计

所有跨语言数据都是 UTF-8 JSON 字符串；返回值由调用方用 `ts_string_free` 释放，
避免两侧分配器互相 free。转换在后台 isolate 执行，进度通过 `NativeCallable.listener`
（必须在主 isolate 创建，否则消息会投递到即将退出的工作 isolate）回到 UI。

## 已知取舍

- PDF→Word 采用“每页高清图 + OOXML 包装”：排版保真优先，文字不可编辑，界面与文档都写明；
- PDF→PPT(矢量)/Excel、视频硬件编码、手写 OCR 标记为 planned，不用近似实现冒充；
  PDF 加密写入（RC4-128 口令）已落地，AES-256 暂缓；
- PDF 水印内置 Helvetica，仅支持 ASCII（CJK 需要嵌入字体子集，尚未做）；
- 网页端无法把 FFmpeg/LibreOffice 这类外部 CLI 编译进 WASM（体积与内存都不现实），
  完整转换走本机/局域网后端；仅纯 Rust 子集（压缩包、部分 PDF 结构操作）列为 Phase 2
  WASM 候选，详见 `docs/web-standalone.md`。
