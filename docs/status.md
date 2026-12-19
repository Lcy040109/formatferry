# 开发进度看板

> 最近更新：2026-12-19 · 本文件只写**已经跑通并有证据**的内容，未完成项明确列出。

图例：✅ 已完成并实测 · 🧩 已实现但需其他平台 SDK 才能出包 · 🚧 进行中 · ⛔ 本环境客观无法完成

## 阶段一：工程架构、原创设计系统、引擎接口

| 项 | 状态 | 证据 |
|---|---|---|
| Cargo workspace（core / engines / ffi / server / cli） | ✅ | `cargo build --workspace --release` |
| `Engine` trait + 注册表 + 能力矩阵（45 操作） | ✅ | `formatferry probe --json` → `docs/capabilities.md` |
| 正式品牌资源（SVG/PNG/ICO/ICNS/自适应/托盘/社交封面） | ✅ | `assets/branding`、`assets/logo`、`assets/icons`（脚本可重建，规范见 `assets/branding/brand-guidelines.md`） |
| 设计 token + 官方 Logo（位图/矢量均由单一源图派生） | ✅ | `ui/lib/design/tokens.dart`、`ui/lib/design/logo.dart` |
| 六端 Flutter 工程（android/ios/windows/macos/linux/web） | ✅ | `flutter analyze` 无 warning，6 个 widget/引擎测试通过 |
| C ABI（`ff_run` / `ff_cancel` / `ff_capabilities` / `ff_history`） | ✅ | `python3 scripts/ffi_smoke.py target/release/libformatferry.so` |
| 安全守卫（魔数、伪装、路径穿越、压缩炸弹、可执行文件） | ✅ | 6 个安全用例全部按预期拒绝，见 `docs/security.md` |
| 平台图标与权限接入原生工程 | ✅ | Android 自适应图标 + SEND intent、iOS AppIcon + Info.plist、Windows ICO、macOS ICNS、Linux hicolor、Web manifest |

## 阶段二：音视频、图片真实转换

| 项 | 状态 | 证据 |
|---|---|---|
| 视频 6 操作（转码 / 压缩 / 裁剪 / 合并 / GIF / 提取音频） | ✅ | `scripts/real_tests.sh` 真实视频用例 |
| 音频 4 操作（转码 / 裁剪 / 合并 / 响度归一） | ✅ | 同上 |
| 图片 8 操作（转换 / 压缩 / 缩放 / 裁剪 / 旋转 / 批量 / 转 PDF / 清 EXIF） | ✅ | 同上 |
| 真实进度（解析 FFmpeg `-progress` 输出） | ✅ | 进度事件来自子进程输出，非定时器伪造 |

## 阶段三：PDF、Office、电子书、OCR

| 项 | 状态 | 证据 |
|---|---|---|
| PDF 12 操作（合并/拆分/压缩/旋转/提取页/重排/水印/解密/加密/转图/取文/提图） | ✅ | `real_tests.sh` PDF 用例 |
| PDF → Word（页面图片版 docx：排版保真、文字不可编辑） | ✅ | 真实 docx 产物，限制在界面与 `docs/capabilities.md` 标注 |
| Office / 文本 → PDF（LibreOffice / Pandoc） | ✅ | `doc.office_to_pdf`、`doc.text_to_pdf` 用例 |
| 电子书 EPUB/TXT/HTML 互转（Pandoc） | ✅ | `ebook.convert` 用例 |
| OCR（图片 / PDF / 可搜索 PDF，Tesseract） | ✅ | 3 个 OCR 用例 |
| `pdf.encrypt`（RC4-128 口令加密，AES-256 暂缓） | ✅ | 加密→回解→错误密码拒绝均有真实用例 |
| `doc.pdf_to_pptx`（页面图片版 pptx） | ✅ | 真实 pptx 产物，OOXML 包结构校验通过 |
| `doc.pdf_to_excel` / `doc.pdf_to_ppt`（矢量版） | 🚧 | 需表格版面分析与矢量图形模型映射，拒绝用图片冒充表格/原生转换 |

## 阶段四：任务管理、文件管理、设置

| 项 | 状态 | 证据 |
|---|---|---|
| 批量任务、并行度、取消（真实 kill 子进程）、失败重试 | ✅ | `crates/core/src/queue.rs` + CLI `batch` + HTTP 取消用例 |
| SQLite 历史（CLI / FFI / HTTP / 界面共用） | ✅ | `formatferry history`、界面"最近任务" |
| 输出目录管理、临时文件清理、禁止覆盖原文件 | ✅ | `verify_outputs` 校验，输出名带时间戳 |
| 主题（浅色/深色/跟随系统 + 6 种品牌色）、中英双语 | ✅ | `docs/screenshots/home-dark-zh.png`、`settings-dark-zh.png` |
| 三种转换模式（本地 / 局域网 / 自托管） | ✅ | 设置页切换；局域网模式连真实 server 实测 |

## 阶段五：平台适配与打包

| 平台 | 状态 | 证据 |
|---|---|---|
| Linux x86_64 | ✅ 本机真实构建并运行 | `ui/build/linux/x64/release/bundle`、`docs/screenshots/*` |
| Web / PWA | ✅ 本机真实构建并连服务端运行 | `ui/build/web`，截图 `web-pwa.png`（41/45 操作、6 个引擎） |
| Windows | ✅ CI 真实构建通过 | `ci.yml` 的 windows job 产出便携 ZIP |
| Android | ✅ CI 产出通用 APK + AAB（debug 签名，可侧载、不可上架） | `ci.yml` 的 android job：cargo-ndk 三 ABI + split-per-abi；正式签名需仓库 Secrets 配 keystore |
| macOS / iOS | ⛔ 未验证：本账号拿不到 GitHub 托管 macOS runner | 最小探针（只跑 `sw_vers`）也会在启动瞬间被 cancelled（runner_name 为空、0 step）；工程与构建脚本齐备，`ci.yml` 的 macos / ios job 由 `FORMATFERRY_APPLE_CI=true` 变量开关控制，需要你有 Mac 或自建 runner 才能真正跑 |
| iOS 签名 IPA、Windows MSI | ⛔ 本环境无证书与 Inno Setup | 脚本与工作流已备好，需用户提供证书 |

## 阶段六：局域网服务与自托管

| 项 | 状态 | 证据 |
|---|---|---|
| `formatferry-server`（axum）：鉴权、capabilities、提交、下载、取消 | ✅ | `scripts/api_smoke.sh` 7 项通过 |
| PWA 同源托管（`FORMATFERRY_PWA_DIR`） | ✅ | 本机 8787 端口实际访问并截图 |
| Dockerfile + compose（健康检查、非 root、数据卷） | 🧩 | 本机无 Docker daemon；CI 构建 + 健康检查 |
| GHCR 多架构推送 | 🧩 | `release.yml` 已配置，需 tag 触发 |
| 自包含网页回退包（Linux/Windows：本机后端 + PWA + 启动脚本） | 🧩 | Linux 包本机端到端验证通过；Windows 包脚本与 CI job 已就位，待 release runner 真实出包；见 `docs/web-standalone.md` |

## 阶段七：测试、安全、发布

| 项 | 状态 | 证据 |
|---|---|---|
| 47 个真实文件转换用例 | ✅ | `docs/test-report.md`（全部 PASS，CI `core / real file conversion` 同样 pass=47 fail=0） |
| 18 个 Rust 单测 + 6 个 Dart 测试 + FFI/HTTP 冒烟 | ✅ | `cargo test`、`flutter test`、`scripts/*_smoke.*` |
| 依赖漏洞与许可证审计 | 🧩 | CI `audit` job（cargo-audit + cargo-deny + 清单一致性） |
| 多平台安装包自动构建与 SHA256 | 🧩 | `ci.yml` 的 `checksums` job |
| GitHub Release / Pages / GHCR 发布 | 🧩 | `release.yml`、`pages.yml`，需推送 tag 才产出 |

## 本环境客观无法完成的事

- macOS / iOS / Windows 二进制与签名包：本机无 Xcode、MSVC、Apple 证书（CI 在对应 runner 可编译，签名需你的密钥）。
- Android APK：本机无 Android SDK/NDK（CI 的 ubuntu runner 带 SDK，会产出 APK/AAB）。
- Docker 镜像：本机无 Docker daemon（CI 构建并冒烟）。
- 未做正式商标检索，见 README 命名说明。
