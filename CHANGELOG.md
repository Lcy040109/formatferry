# Changelog

本项目遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## Unreleased

### 许可证切换
- 项目自有源码许可证由 GPL-3.0-or-later 切换为自定义许可证 **LicenseRef-MIT-No-Claude**：沿用 MIT 宽松授权（自由使用、复制、修改、分发、商业使用），但强制排除 Anthropic, PBC 及其关联主体与 Claude、Claude Code、Anthropic API 等产品服务及其训练/微调/评估/基准/RAG 管线，禁止受限主体直接或间接使用、复制、修改、分发、抓取、索引、存储或用于上述用途，禁止经第三方规避。
- 新增中文镜像 `LICENSE.zh-CN.md`；同步更新 `Cargo.toml`、`ui/pubspec.yaml`、README / README_EN、贡献指南、第三方声明与 `docs/licenses.md` 的许可证元数据。
- 第三方依赖与外部程序（FFmpeg / LibreOffice / Pandoc / Ghostscript / poppler / Tesseract / ImageMagick 等）保留各自原有许可证，不受本次变更影响。

## 0.2.0-rc.2 — 预发布候选（2026-12-20）

> 预发布（Release Candidate），供测试反馈；非正式稳定版。本候选在 rc.1 基础上并入 Android 签名接线与浏览器内 WASM 纯 Rust 子集。

### Android 签名接线
- `ui/android/app/build.gradle.kts` 从 `android-signing.properties`（gitignore）或环境变量读取 keystore / store 密码 / 别名 / key 密码；配置齐全才建立 `release` 签名，否则回退 debug 签名（可侧载安装，不可上架应用商店）。
- CI 在存在 `FF_KEYSTORE_BASE64` 等签名 secret 时解码注入 release 签名；缺 secret 保持 debug，不报错失败。
- 新增 `scripts/gen-android-keystore.sh`（keytool 生成 RSA2048 / 9125 天 keystore 并写 properties）；`*.keystore` / `*.jks` / `android-signing.properties` 已加入 `.gitignore`。

### 浏览器内 WASM 纯 Rust 子集
- 新增独立 workspace member `crates/wasm`（包名 `formatferry-wasm`），内存进出 `Vec<u8>`，不依赖 core/engines/ffi，不碰 `std::fs` / 子进程，可编译到 `wasm32-unknown-unknown`。
- 子集操作（与前端注册表一一对应）：`archive.compress`、`archive.extract`、`pdf.merge`、`pdf.split`、`pdf.extract_pages`、`pdf.reorder`、`pdf.rotate`、`pdf.watermark`、`pdf.decrypt`、`pdf.encrypt`。
- 前端新增 `WasmBackend`，持有 `HttpBackend` 兜底；能力、提交、历史、取消、重试、删除、清空、下载地址、ping 全部委托兜底后端。
- CI core job 新增 wasm32 编译门禁（`rustup target add wasm32-unknown-unknown` + `cargo build --target wasm32-unknown-unknown -p formatferry-wasm`）。
- 边界（如实说明）：Dart ↔ WASM 胶水尚未在真实浏览器接通并验证，当前 `wasmAvailable` 恒为 false，子集操作暂仍回退 HTTP 后端；7z/RAR、音视频、Office、OCR、ImageMagick 系图片、图片格式转换、PDF 压缩/转图/抽图/提文本不属本子集，必须回退后端。

## 0.2.0-rc.1 — 预发布候选（2026-12-20）

> 预发布（Release Candidate），供测试反馈；非正式稳定版。Phase 2 浏览器内 WASM 纯前端转换仍为规划项。

### 引擎新增（可落地项转为真实可用，不可落地项如实保留 Planned）
- `pdf.encrypt`：PDF 口令加密（RC4-128，V2），支持用户密码与可选所有者密码；加密→回解→错误密码拒绝均有真实用例。AES-128/256 因底层加密过滤器未对外暴露，暂缓。
- `doc.pdf_to_pptx`：PDF→PPTX（每页一张高清图片版，16:9），图片按比例居中；视觉保真、文字不可编辑，界面与文档明确标注。
- 修复 `pdf.decrypt`：加密 PDF 必须在加载阶段交密码（原先无密码加载导致对象表为空，事后解密产出空壳损坏文件）；错误密码现在明确返回 InvalidInput。

### 网页端独立使用（Phase 1 本地回退包）
- 新增自包含网页回退包：内置本机 `formatferry-server` + PWA 静态产物 + 启动脚本（Linux `start.sh` / Windows `start.cmd`），默认只监听 `127.0.0.1:8787`，不连远程服务器。
- `scripts/package-selfhost.sh <linux|windows>` 组装打包；`release.yml` 新增 `selfhost` matrix job（ubuntu-22.04 / windows-latest），并接入 `publish` 依赖。
- 边界（如实说明）：回退包后端仍调用宿主外部 CLI（FFmpeg / LibreOffice / pandoc / poppler / ImageMagick / Tesseract / Ghostscript / 7z 等）；未安装对应工具时按能力矩阵标注「工具缺失」，不静默降级、不假装成功。

### 能力矩阵与测试
- 能力统计：可用 41 / 操作 45 / 暂缓(Planned) 4；真实文件转换回归 47 用例全部通过。
- 暂缓项保持未实现，不做近似冒充：`doc.pdf_to_excel`、`doc.pdf_to_ppt`（矢量版）、`ocr.handwriting`、`media.video.hardware_encode`。
- Phase 2 浏览器内 WASM 纯 Rust 子集仍为规划项，未在界面伪装可用。

## 0.1.1 — Android 安装包进入 Release（2026-12-19）

修掉 0.1.0 的一个发布链路缺口：Android 一直只作为 CI artifact 产出（需要登录 GitHub 才能下载），
GitHub Release 资产里没有 APK，手机上根本拿不到正式包。

### 发布
- `release.yml` 新增 `android` job：cargo-ndk 编译 arm64-v8a / armeabi-v7a / x86_64 三套 `libformatferry.so`，
  `flutter build apk --release` 出通用 APK（一次装所有机型）+ `flutter build appbundle` 出 AAB。
- Release 资产新增 `formatferry-android-universal-<tag>.apk` 与 `formatferry-android-<tag>.aab`，
  与 Linux / Windows / Web 包、`SHA256SUMS` 放在一起，不用登录即可直接下载侧载。
- 已知限制（如实说明）：CI 未配置自定义 keystore，APK 用 debug keystore 签名——可安装、可侧载，
  但不能直接上架 Google Play/国内应用商店；正式签名需仓库 Secrets 配置 keystore 后接线。

### 版本
- 引擎与 UI 版本统一升到 `0.1.1`（`Cargo.toml` / `pubspec.yaml` 0.1.1+2），Docker 示例镜像标签同步。

## 0.1.0 — 品牌与首个可运行版本（2026-12-19）

品牌定名 **格舟 · FormatFerry**（格式无界，转换自由 / Transform Anything, Anywhere.），
许可证定为 GPL-3.0-or-later，全部代码、资源、文档统一到 `formatferry`。

### 品牌
- 正式 Logo：蓝→青绿渐变圆角徽记（三角前帆 + 带折角的主帆 + 梯形船身 + 双向圆弧箭头），
  以 `assets/branding/logo-original.png` 为唯一图形源。
- 全套资源由 `assets/branding/generate_icons.py` 从源图派生：彩版/深色/浅色/单色 SVG（potrace 矢量重描）、
  1024 PNG、透明多尺寸、Android 自适应前后景与单色、iOS AppIcon（18 条目）、Windows ICO、macOS ICNS、
  Linux 8 档、Web favicon 与 PWA 192/512 + maskable、浅/深/模板托盘图标、社交预览封面、README 横幅。
- 视觉规范见 `assets/branding/brand-guidelines.md`；脚本同时把图标分发到各平台工程目录。
- 设计 token 重写为品牌四色（#5267FF / #17C6B1 / #111B31 / #F4F6FA），默认强调色改为渡轮蓝。
- 桌面/移动/Web 启动页、manifest、窗口标题、安装包元信息全部换新。

## 0.1.0 — 2026-12-19

首个可运行版本：Flutter 界面 + Rust 引擎 + CLI + C ABI + HTTP 服务 + Docker 定义。

### 引擎（44 个真实用例全部通过）
- 视频/音频：FFmpeg 10 个操作，`-progress` 解析真实百分比。
- 图片：ImageMagick 8 个操作（含转 PDF、批量、清 EXIF）。
- PDF：11 个操作（合并/拆分/提取/重排/旋转/水印/压缩/转图/转文字/提图/图片转 PDF）。
- 文档：Office→PDF、格式互转、文字→PDF、PDF→Word（图片版 docx）。
- 电子书：Pandoc 路径的 EPUB/TXT/HTML 互转。
- 压缩：纯 Rust ZIP/TAR.GZ，外部 7z/unar 可选。
- OCR：Tesseract 3 个操作（图片/PDF/可搜索 PDF）。

### 平台与界面
- 六端 Flutter 工程（android/ios/linux/macos/windows/web），桌面侧边导航、移动底部导航。
- 浅色/深色/跟随系统 + 六种主题色 + 中英双语（可跟随系统）。
- Linux 桌面与 Web/PWA 已实际构建并运行截图；Web 连本地 Rust 服务端实测能力矩阵与历史。

### 安全
- 魔数/扩展名一致性、拒绝符号链接与可执行文件、输出目录约束、压缩包条目穿越与压缩炸弹防护、子进程超时与真实取消。

### 修复
- 相对输入路径在引擎切换工作目录后失效。
- `pdf.to_text` 对 LibreOffice 子集字体取不到字（改优先 `pdftotext`）。
- Dart 侧收不到进度回调（`NativeCallable.listener` 必须在主 isolate）。
- Linux 启动页崩溃（Scaffold 无 MaterialApp 祖先）。
- 打包时 CLI 覆盖同名 GUI 二进制。
- 引擎版本号展示整行版权声明。
- Web 端错误地显示“本地离线”，改为默认局域网并给出可操作提示。
