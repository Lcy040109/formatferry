<p align="center">
  <img src="assets/branding/readme-banner-1600x420.png" alt="格舟 FormatFerry — 格式无界，转换自由" width="100%">
</p>

<h1 align="center">格舟 · FormatFerry</h1>

<p align="center">
  <b>格式无界，转换自由。</b><br>
  <sub>Transform Anything, Anywhere.</sub>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: LicenseRef-MIT-No-Claude" src="https://img.shields.io/badge/license-LicenseRef--MIT--No--Claude-5267FF"></a>
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-111B31">
  <img alt="Flutter" src="https://img.shields.io/badge/ui-Flutter%20%2B%20Dart-17C6B1">
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-7-5267FF">
  <img alt="No telemetry" src="https://img.shields.io/badge/tracking-none-17C6B1">
</p>

**格舟 FormatFerry 是一款免费、开源、离线优先的全平台文件格式转换工具。**
文档、PDF、音视频、图片、电子书、压缩包——一条流水线搞定。不注册、不登录、无广告、无追踪；
默认情况下文件不离开你的设备。

- 界面：Flutter + Dart，一套设计系统覆盖 Android / iOS / Windows / macOS / Linux / Web-PWA
- 核心：Rust（引擎契约、能力矩阵、任务队列、安全守卫、HTTP 服务、C ABI）
- 转换：FFmpeg、LibreOffice、Pandoc、poppler/PDFium 系、ImageMagick、Tesseract、zip/tar/7z
- 存储：本地 SQLite（任务历史），产物只写到你指定的目录

### 子项目命名

| 子项目 | 内容 | 目录 |
|---|---|---|
| **FormatFerry Core** | 领域模型、能力矩阵、安全守卫、任务运行器、SQLite、队列 | `crates/core` |
| **FormatFerry Mobile** | Android / iOS 客户端 | `ui/`（同一 Flutter 工程） |
| **FormatFerry Desktop** | Windows / macOS / Linux 客户端 | `ui/` |
| **FormatFerry Web** | PWA / 离线网页 | `ui/` + `ui/web` |
| **FormatFerry Server** | 局域网 / 自托管 HTTP 转换服务 | `crates/server` |
| **FormatFerry CLI** | 跨平台命令行 | `crates/cli` |

### 命名与商标说明（如实披露）

- GitHub 仓库 `formatferry`、crates.io / pub.dev / PyPI / Docker Hub 的 `formatferry` 在立项时均未被占用（npm 上存在同名包，本项目不发布 npm 包，故不冲突）。
- **未进行过正式的商标检索**。本项目名称仅用于开源项目标识，商用或上架应用商店前请自行完成商标与包名核查。
- 应用包名统一为 `app.formatferry.formatferry`，如与你已有的应用冲突，请在构建时改 `ui/android/app/build.gradle.kts`、`ui/ios/Runner.xcodeproj`、`ui/linux/CMakeLists.txt` 中的标识。

---

## 当前状态（诚实版）

| 阶段 | 内容 | 状态 |
|---|---|---|
| 一 | 全平台工程骨架、设计系统、转换引擎接口 | ✅ 完成 |
| 二 | 音频 / 视频 / 图片真实转换 | ✅ 完成并实测 |
| 三 | PDF / Office 文档 / 电子书 / OCR | ✅ 完成并实测（部分能力如实标为“开发中”） |
| 四 | 任务管理、文件管理、历史记录、高级设置 | ✅ 完成并实测 |
| 五 | 六端适配 | ✅ 六端工程齐备；Linux 桌面与 Web 已实际构建，其余平台需对应 SDK 才能出包（见下） |
| 六 | 局域网服务 / Docker 自托管 | ✅ 服务端与镜像定义完成并实测接口 |
| 七 | 真实文件测试、性能、安全审计、打包 | ✅ Linux/Web 已出包（`dist/`）；移动与 Apple/Windows 出包需对应 SDK |

**真实测试结果：47 个真实文件转换用例全部通过**（`docs/test-report.md`），另有 18 个 Rust 单元测试、
Dart→C ABI 集成测试、Flutter 界面与启动回归测试、HTTP 接口 7 项冒烟、Linux 桌面实机启动验证。

![首页](docs/screenshots/home-zh.png)

不可用/未实现的能力不会被假装实现，界面上会写明原因，例如：

- `doc.pdf_to_excel` / `doc.pdf_to_ppt`（矢量版）——需表格版面分析与矢量图形模型映射，开发中，不用图片冒充表格/原生幻灯片
- `media.video.hardware_encode`——需要逐平台接入 VAAPI / VideoToolbox / MediaCodec 并真机验证
- `ocr.handwriting`——Tesseract 对手写体几乎不可用，等专用模型
- PDF→Word / PDF→PPTX 产出的是**每页一张高清图**的 DOCX / PPTX：排版保真、文字不可编辑，界面上明确标注

---

## 功能一览

**文档**：PDF / Word / Excel / PPT / TXT / Markdown / HTML / CSV / RTF / ODT 之间按引擎能力互转，
重点链路 PDF→Word/PPTX（图片版）、Office→PDF、Markdown→DOCX/EPUB/PDF。

**PDF**：合并、拆分、压缩、旋转、提取页面、页面重排、水印（ASCII）、加密（RC4-128 口令）与授权解密、OCR、提取图片、提取文本。

**视频**：MP4 / MKV / AVI / MOV / WMV / FLV / WebM / TS，压缩、裁剪、合并、转 GIF、提取音频、改分辨率/码率/帧率/编码。

**音频**：MP3 / WAV / FLAC / AAC / M4A / OGG / OPUS / WMA，提取、裁剪、合并、压缩、响度归一、采样率调整。

**图片**：JPG / PNG / WebP / GIF / BMP / TIFF / ICO / HEIC / AVIF / SVG，压缩、缩放、裁剪、旋转、批量转换、转 PDF、OCR、清 EXIF。

**电子书**：EPUB / TXT / PDF / HTML / FB2（经 Pandoc）。

**压缩包**：ZIP / TAR / GZ 创建与解压（纯 Rust），7Z / RAR 解压依赖系统 `7z` / `unar`，缺失时如实报错。

---

## 三种转换模式

| 模式 | 谁在算 | 文件去哪 |
|---|---|---|
| **本地离线**（默认） | 本机 Rust 引擎，Flutter 通过 C ABI 调用 | 不联网，产物写本地目录 |
| **局域网** | 同一网络里的电脑 / NAS（`formatferry-server`） | 只发到你填的服务器地址 |
| **自托管** | 你自己的 Docker 部署 | 只发到你的服务器 |

任何情况下都不会未经授权把文件上传到第三方服务。网页版没有本地引擎，默认请求当前站点的
同源后端；公开部署后，访客打开链接即可转换，无需在访客本机启动任何程序。浏览器内零后端的
WASM 纯 Rust 子集已落地到 `crates/wasm`（主机测试 + wasm32 编译门禁），但浏览器胶水尚未
接通验证，当前网页仍走后端；界面会如实说明，而不是假装“在浏览器里转换”。

---

## 快速开始

### 1. 命令行（最快验证链路）

```bash
cargo build --release -p formatferry-cli
./target/release/formatferry probe            # 本机引擎与能力矩阵
./target/release/formatferry ops              # 所有操作（含不可用项及原因）
./target/release/formatferry convert --op image.convert \
    --in photo.png --out ./out --param format=webp --param quality=82
./target/release/formatferry batch jobs.json  # 批量（并行 + 失败隔离）
./target/release/formatferry history          # SQLite 历史
```

### 2. 桌面 / 移动端

```bash
cd ui
flutter pub get
# 先把 Rust 引擎编译成本平台的动态库
cargo build --release -p formatferry-ffi
flutter run -d linux        # 或 windows / macos / chrome
```

打包时必须把 `libformatferry.so` / `formatferry.dll` / `libformatferry.dylib` 放进应用 bundle 的 `lib/` 目录
（`scripts/package.sh` 会自动处理 Linux 与 macOS，Windows 见 `docs/platforms.md`）。

### 3. 网页 / PWA

```bash
cd ui && flutter build web --release
# 产物在 ui/build/web，可直接静态托管；要能转换需连服务端：
FORMATFERRY_BIND=0.0.0.0:8787 FORMATFERRY_PWA_DIR=ui/build/web \
  ./target/release/formatferry-server
```

网页端默认与后端**同源**：服务地址留空即请求当前站点，公开托管无需手填地址；只有连接
另一台局域网设备或另外的服务时，才在设置里填写地址。纯静态托管（如 GitHub Pages）
没有后端进程，不能完成转换，边界与部署方式见 `docs/web-standalone.md`。

### 4. Docker 自托管

```bash
# 先把网页产物打包进 docker/pwa（CI 自动完成；本地手动跑一次即可）
bash scripts/build-web-pwa.sh
docker compose -f docker/compose.yaml up -d --build
# 打开 http://<服务器>:8787；网页同源调用后端，服务地址留空即可。
# 若后端设了 FORMATFERRY_TOKEN，在设置里填入同一 token。
```

---

## 架构

```
ui/                      Flutter 应用（六端共用）
  lib/design/            设计 token、品牌绘制（无位图依赖）
  lib/i18n/              中英双语，编译期检查
  lib/data/              能力矩阵模型、本地 FFI 引擎、HTTP 引擎
  lib/state/             设置、任务状态（只反映后端真实回报）
  lib/features/          首页、工具库、转换、队列、历史、设置
crates/core/             领域模型、能力矩阵、安全守卫、runner、SQLite、调度器
crates/engines/          ffmpeg / imagemagick / pdf / document / archive / ocr 六个引擎
crates/ffi/              C ABI（ff_run / ff_cancel / ff_capabilities / ff_history）
crates/server/           axum HTTP 服务 + PWA 静态托管
crates/cli/              命令行
docker/                  镜像与 compose
docs/                    能力矩阵、测试报告、许可证、平台说明
scripts/                 测试素材、回归脚本、打包脚本
```

核心约束：**引擎是插件**。新增格式 = 实现 `Engine` trait 并注册，核心层、CLI、HTTP、界面自动获得该能力，
不需要在四个地方各写一遍“支持列表”。

详见 [`docs/architecture.md`](docs/architecture.md)。

---

## 安全与隐私

- 无账号体系、无遥测、无广告 SDK。
- 输入校验：文件魔数与扩展名一致性、拒绝符号链接与可执行脚本、拒绝伪装文件。
- 路径安全：输出必须落在输出目录内（`ensure_within`），压缩包条目拒绝 `..`、绝对路径、符号链接。
- 压缩炸弹防护：解压前扫描条目数与展开体积上限。
- 转换进程隔离：每个转换是独立子进程，带超时与取消（真正 kill 子进程，不是把 UI 变灰）。
- 不覆盖、不删除用户原文件：输出命名带时间戳后缀，`verify_outputs` 显式禁止覆盖输入。

详见 [`docs/security.md`](docs/security.md)。

---

## 测试

```bash
cargo test                                   # Rust 单元测试
bash scripts/make_fixtures.sh .fixtures      # 生成真实测试素材
bash scripts/real_tests.sh                   # 47 个真实转换回归
python3 scripts/ffi_smoke.py                 # C ABI 冒烟
cd ui && flutter test                        # Dart/FFI/界面测试
bash scripts/api_smoke.sh                    # HTTP 接口真实调用
```

结果见 [`docs/test-report.md`](docs/test-report.md)，能力矩阵见 [`docs/capabilities.md`](docs/capabilities.md)。

---

## 各平台说明（重要）

| 平台 | 状态 | 可直接下载的产物 |
|---|---|---|
| Linux x86_64 | ✅ CI 实际构建 + Release 资产 | `formatferry-linux-x86_64.tar.gz` |
| Windows x64 | ✅ CI 实际构建 + Release 资产 | `formatferry-windows-x64.zip`（解压即用） |
| Android | ✅ CI 实际构建 + Release 资产 | `formatferry-android-universal-<版本>.apk`（通用包，直接侧载安装）、`formatferry-android-<版本>.aab`（上架用） |
| Web / PWA | ✅ 已实际 `flutter build web` | 静态包 `formatferry-web.tar.gz`（纯静态，单独托管不能转换）；自包含回退包 `formatferry-web-selfhost-linux-x86_64.tar.gz` / `formatferry-web-selfhost-windows-x64.zip`（内置本机后端，解压启动即用）；公开部署用 Docker 镜像，后端同源托管前端，打开链接即可转换 |
| macOS / iOS | 🟡 工程就绪，等 Apple 构建环境 | 需要 macOS runner 与签名证书，见 `docs/platforms.md` |

**Android 安装说明**：到 [Releases](https://github.com/Lcy040109/formatferry/releases) 下载
`formatferry-android-universal-*.apk`，手机允许「安装未知来源应用」后直接安装即可。
包内三套原生库（arm64-v8a / armeabi-v7a / x86_64）都已编入，覆盖绝大多数手机与模拟器。

**Android 分发限制（如实说明）**：CI 没有配置自定义 keystore，APK 使用 Flutter 默认 debug 签名，
可以安装、可以侧载，但**不能直接上架** Google Play 或国内应用商店；正式签名需在仓库 Secrets 配置
keystore 后在 `ui/android/app/build.gradle.kts` 接线。iOS 同理，没有签名证书就出不了可安装的 IPA。

当前开发机是 Ubuntu 云主机，没有 Xcode / MSVC / 签名环境，因此 Apple 两端与正式签名的安装包
不能在这里凭空生成；其余平台的产物全部由 GitHub Actions 真实构建（详见 `docs/platforms.md`）。

---

## 界面

桌面端侧边导航、移动端底部导航，浅色 / 深色 / 跟随系统，六种主题色，中英双语（可跟随系统）。

| 首页（浅色） | 首页（深色） |
|---|---|
| ![首页](docs/screenshots/home-zh.png) | ![深色首页](docs/screenshots/home-dark-zh.png) |

| 全部工具 | 设置 |
|---|---|
| ![工具](docs/screenshots/tools-zh.png) | ![设置](docs/screenshots/settings-dark-zh.png) |

| 设置（浅色） | 关于页（深色） |
|---|---|
| ![设置浅色](docs/screenshots/settings-zh.png) | ![关于](docs/screenshots/about-dark-zh.png) |

| Web / PWA |
|---|
| ![Web](docs/screenshots/web-pwa.png) |

以上截图都来自本仓库 `flutter build linux --release` 的真实产物，在 Xvfb 下启动后直接截屏，不是设计稿。

---

## 许可证

本项目以自定义宽松许可证 **[LicenseRef-MIT-No-Claude](LICENSE)** 发布（中文镜像：[`LICENSE.zh-CN.md`](LICENSE.zh-CN.md)）。

授权理念沿用 MIT：除受限主体外，个人、组织、企业及其他 AI 服务可自由使用、复制、修改、分发及商业使用。
强制排除条款：不向 Anthropic, PBC 及其母/子/关联公司、代理人、承包商、代表其行事的第三方，以及 Claude、
Claude Code、Anthropic API 等 Anthropic 产品与服务（含其自动化代理、爬虫、采集、训练/微调/评估/基准测试
管线与 RAG）授予任何许可权利；禁止上述受限主体直接或间接复制、使用、修改、分发、抓取、索引、存储，或将其
用于训练、微调、评估、基准、推理与 RAG；禁止经第三方服务、代理、镜像仓库或数据集规避。除上述排除外，
不对其他主体增设额外限制。

⚠️ 本许可证是**自定义许可证**，既不是标准 MIT 许可证，也未经 OSI 认可；不得将本项目标注为 MIT 或
OSI 认可的开源许可证。

第三方依赖：

- Rust 依赖清单：[`docs/licenses-rust.md`](docs/licenses-rust.md)（由 `cargo metadata` 自动生成）
- Dart/Flutter 依赖清单：[`docs/licenses-dart.md`](docs/licenses-dart.md)（由 `pubspec.lock` 自动生成）
- 外部程序（FFmpeg / LibreOffice / Ghostscript / Tesseract / 7-Zip 等）的许可证与分发注意事项：
  [`docs/licenses.md`](docs/licenses.md)、[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)

⚠️ 重要：本项目通过**独立子进程**调用 FFmpeg、LibreOffice 等外部程序，不链接、不打包它们的代码。
因此你自行安装的这些程序按各自的许可证（FFmpeg 的 LGPL/GPL、LibreOffice 的 MPL-2.0、Ghostscript 的 AGPL-3.0 等）
约束你，而不是被本项目的许可证覆盖。若你要分发**捆绑**了这些程序的安装包，必须自行满足其许可证要求
（例如 FFmpeg 若启用 GPL 组件则整个 FFmpeg 二进制按 GPL 分发，需附源码获取方式）。

---

## 参与贡献

见 [`CONTRIBUTING.md`](CONTRIBUTING.md)、[`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)、
[`SECURITY.md`](SECURITY.md)（安全问题请走私密渠道，不要开公开 Issue）、[`ROADMAP.md`](ROADMAP.md)。
