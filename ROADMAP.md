# 路线图 · Roadmap

> 原则：**先能用，再好看**。每个阶段结束都要有真实文件测试证据（`docs/test-report.md`），
> 做不到的能力标为 planned 并写明原因，绝不用假进度填充。

## v0.1 · 地基（已完成）

- [x] Cargo workspace：`formatferry-core` / `formatferry-engines` / `formatferry-ffi` / `formatferry-server` / `formatferry-cli`
- [x] `Engine` trait + 注册表 + 能力矩阵（45 个操作，含不可用项及原因）
- [x] 安全守卫：魔数校验、路径穿越、压缩炸弹、可执行文件拒绝、子进程隔离
- [x] SQLite 任务历史 + 队列（并行度、优先级、取消、重试）
- [x] 原创设计系统：品牌四色、折纸帆船 Logo（矢量绘制，无位图依赖）、明暗主题、六色强调
- [x] Flutter 六端工程 + 桌面侧边导航 / 移动底部导航

## v0.2 · 真转换（进行中）

- [x] 音视频：转码、压缩、裁剪、合并、GIF、提取音频、响度归一（FFmpeg）
- [x] 图片：转换、压缩、缩放、裁剪、旋转、批量、转 PDF、清 EXIF（ImageMagick）
- [x] PDF：合并、拆分、压缩、旋转、提取页、重排、水印、解密、加密（RC4-128）、提取图片/文本、OCR
- [x] 文档：Office→PDF、文本→PDF、PDF→Word（图片版）、PDF→PPTX（图片版 16:9）、Markdown/HTML→DOCX/EPUB（LibreOffice/Pandoc）
- [x] 压缩包：ZIP/TAR/GZ 创建与解压
- [x] `pdf.encrypt`：lopdf V2 RC4-128 口令加密（AES-128/256 暂缓，底层加密过滤器未对外暴露）
- [x] `doc.pdf_to_pptx`（图片版）：poppler 逐页高清图 + 手写 OOXML 包，文字不可编辑已在界面/文档标注
- [ ] `doc.pdf_to_excel`：基于版面分析的表格抽取 → XLSX

## v0.3 · 体验

- [ ] 批量任务面板、拖拽排序、任务详情日志分级
- [ ] 转换参数预设与"最近使用"
- [ ] 文件预览：PDF/图片/音视频原生预览
- [ ] 移动端：相机扫描、系统分享接收、完成通知、后台任务
- [ ] 完整中英文文案复核 + 繁体

## v0.4 · 平台与分发

- [ ] Windows MSI/便携版、macOS DMG（公证）、Linux AppImage/DEB/RPM
- [x] Android APK/AAB（arm64-v8a / armeabi-v7a / x86_64，当前 debug 签名可侧载、不可上架）
- [ ] iOS Xcode 工程 + 可签名 IPA 流程
- [ ] 六端原生库（FFI）交叉编译与打包脚本
- [x] Web：PWA 离线壳；Phase 1 本机自包含回退包（内置 server + PWA + 启动脚本）
- [~] Phase 2 浏览器内 WASM：Rust 纯 Rust 内存子集（`crates/wasm`，主机测试 + wasm32 编译门禁）已落地；Dart 浏览器胶水接通与端到端验证待办

## v0.5 · 局域网与自托管

- [ ] mDNS 服务发现，手机扫码配对
- [ ] Docker 多架构镜像（amd64/arm64）发布到 GHCR
- [ ] 服务端配额、并发限制、审计日志

## 长期

- [ ] 硬件编码（VAAPI / VideoToolbox / MediaCodec / NVENC）
- [ ] OCR 手写体与版面还原（PaddleOCR）
- [ ] 插件市场：第三方引擎以动态库形式加载
- [ ] PDF→Word 可编辑版（版面分析 + 文本重排）

## 明确不做

- 不做账号体系、不做云端存储、不做广告、不做用户行为追踪。
- 不提供"看起来能用"的假转换。
