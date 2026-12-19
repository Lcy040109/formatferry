# 安全与隐私

## 承诺

- 不需要账号，没有登录、没有广告、没有第三方统计或崩溃上报 SDK。
- 本地模式：所有处理在本机完成，代码里没有“偷偷上传”的代码路径——`LocalBackend` 只调用 C ABI，
  不引入任何网络客户端。
- 局域网 / 自托管模式：只请求用户在设置里填写的地址；请求带 `Authorization: Bearer <token>`（若已设置）。
- 不覆盖、不删除用户原文件：输出文件名 `<原名>-<类型>-<时间戳>.<扩展名>`，
  `verify_outputs()` 显式检查“输出不能等于任一输入”。

## 输入校验（`crates/core/src/guard.rs`）

| 风险 | 措施 |
|---|---|
| 扩展名伪装（把 .exe 改名 .mp4） | 读魔数指纹，与扩展名要求的集合比对，不匹配直接 `InvalidInput` |
| 符号链接指向别处 | 拒绝符号链接输入，规范化后再做包含关系判断 |
| 空文件 / 超大文件 | 空文件拒绝；`Limits.max_input_bytes` 默认 8 GiB，可配置 |
| 可执行/脚本输入 | 识别 PE / ELF / Mach-O / shebang，直接拒绝 |
| 路径穿越 | 所有产物路径经 `ensure_within(output_dir)`，规范化后必须仍在输出目录内 |
| 压缩炸弹 | 解压前扫描条目数量、单条与总展开体积、条目路径 |
| 压缩包内符号链接/绝对路径/`..` | 条目名检查，命中即拒绝整包 |
| 进程失控 | 每个转换是独立子进程，带超时（默认 1 小时）与取消轮询，超时/取消会真的 kill |
| 并发把机器拖死 | `Limits.max_parallel` 限制 worker 数（默认 CPU 核数，最多 4） |

## 服务端

- 默认只监听 `127.0.0.1:8787`。对局域网开放必须显式设置 `FORMATFERRY_BIND=0.0.0.0:8787`。
- 设置 `FORMATFERRY_TOKEN` 后，所有 `/api/*` 需要 Bearer token 或 `X-FormatFerry-Token`；
  未设置时会在启动日志里明确提示“auth: off”。
- 上传文件名只取基名并替换 `/\:*?"<>|` 与控制字符，去除前导点，长度截断到 120。
- 上传体积受 `Limits.max_input_bytes` 限制，超限返回 413。
- 产物下载只允许访问任务 `outputs` 列表里的路径，按索引取，不接受任意路径参数。
- 进程重启时把残留的 `Queued/Running` 任务标记为失败（`fail_interrupted`），不会出现永远“进行中”。
- 容器内以非 root 用户（uid 10001）运行，`/data` 为唯一可写卷。

## 数据落地

| 数据 | 位置 | 说明 |
|---|---|---|
| 设置 | 本机 `shared_preferences` | 主题、语言、模式、服务器地址与 token |
| 任务历史 | 本地 SQLite `formatferry.db` | 只存任务元数据与产物**路径**，不存文件内容 |
| 上传文件 | 服务端 `data/inbox/<job>/` | 任务结束后不会自动删除（用户可自行清理） |
| 产物 | 用户选择的输出目录 | 永不自动删除 |

> 提示：`data/inbox` 与 `data/outbox` 会随使用增长。当前版本不提供自动清理，
> 需要定时清理请用宿主机的 cron 或容器 volume 策略；这比“悄悄删用户文件”更安全。

## 供应链

- Rust 依赖共 81 个，Flutter/Dart 依赖 103 个，清单在 `docs/licenses-rust.md` / `docs/licenses-dart.md`。
- 外部程序（FFmpeg、LibreOffice、Ghostscript、Tesseract、7-Zip、unar）由系统包管理器安装，
  Docker 镜像固定 Debian bookworm 基础镜像；分发安装包时需遵守各自许可证（见 `docs/licenses.md`）。
- 建议发布前执行 `cargo audit` 与 `flutter pub outdated` 复核已知漏洞。
