# 网页端独立使用：混合架构与边界

> 状态：Phase 1（本地回退包）已随版本发布；Phase 2 的 Rust 纯 Rust 内存子集已落地并通过
> wasm32 编译门禁，但浏览器胶水尚未接通验证，未完成的能力不会在界面里假装可用。

## 1. 为什么纯静态网页不能直接转换

Flutter 桌面/手机端通过 `dart:ffi` 加载 Rust 原生引擎（`libformatferry.so/.dll`），
而浏览器构建**不支持 dart:ffi**，也无法加载原生二进制。此外引擎的大部分操作是调用
操作系统级外部命令行程序，浏览器沙箱里没有这些进程：

| 外部 CLI | 承担的操作 |
|---|---|
| FFmpeg / ffprobe | 全部视频、音频转换、压缩、裁剪、合并、抽音频、转 GIF |
| LibreOffice (soffice) | Office 文档 → PDF、文本 → PDF |
| pandoc | Markdown/HTML/EPUB/DOCX 等文档互转、电子书 |
| ImageMagick | 图片格式转换、压缩、缩放、裁剪、旋转、EXIF 剥离 |
| Tesseract | OCR（图片/PDF/可搜索 PDF） |
| Ghostscript | PDF 压缩 |
| poppler（pdftoppm/pdftotext/pdfimages） | PDF 转图片、提文本、抽图 |
| 7z / unar | 7Z、RAR 解压 |

因此 PWA 静态产物本身只是前端；转换必须有一个后端执行进程。

## 2. 混合方案（Phase 1 + Phase 2）

```
浏览器（PWA / Flutter web）
  ├─ Phase 2：WASM 引擎 ── 纯 Rust 子集在浏览器内离线完成，零后端
  └─ Phase 1：本地/局域网后端 ── 子集外操作回退到本机 formatferry-server
         └─ 自包含网页回退包：server 二进制 + pwa 静态产物 + 启动脚本，
            本机 127.0.0.1 起服务，浏览器打开，不连远程服务器
```

### 2.1 Phase 1：本地回退包（已交付）

Release 产物提供 `formatferry-web-selfhost-<os>-<arch>` 包：

```
formatferry-web-selfhost/
├─ bin/formatferry-server(.exe)   # 本机后端，监听 127.0.0.1:8787
├─ pwa/                           # 网页静态产物（首页、JS、图标）
├─ start.sh / start.cmd           # 启动后端并打开浏览器
└─ README.md
```

用法：解压后运行启动脚本即可。后端只监听本机回环地址，不向局域网暴露；
需要局域网共享时设置 `FORMATFERRY_BIND=0.0.0.0:8787`。

**边界（如实说明）**：这个包里的后端仍然会调用上表中的外部 CLI。
在一台没装 FFmpeg/LibreOffice 等工具的机器上，对应操作会按能力矩阵如实显示
「工具缺失」，而不是报错或假装成功。需要完整转换能力时，在本机安装对应工具，
或使用局域网/Docker 自托管后端。

### 2.1.1 公开站点托管：像普通网站一样打开就用

把后端和网页打包在同一个服务里公开部署，访客打开链接即可转换，不需要在访客本机
启动任何程序，也不需要手填服务地址。

**前端默认行为（同源）**：网页由哪个站点提供，接口就请求那个站点的后端。
服务地址留空即表示「同源（same origin）」，无需填写 `127.0.0.1`；只有要连接
另一台局域网设备或另外的自托管服务时，才在设置里填写对应地址。

**Docker 部署（推荐）**：

镜像内同时包含 `formatferry-server` 后端和构建好的 PWA 静态产物，后端同源托管
前端与 `/api` 接口：

```bash
docker run -d --name formatferry -p 8787:8787 \
  -e FORMATFERRY_BIND=0.0.0.0:8787 \
  -e FORMATFERRY_TOKEN=change-me \
  -v formatferry-data:/data \
  ghcr.io/Lcy040109/formatferry:latest
```

- `FORMATFERRY_BIND`：监听地址，公开部署必须 `0.0.0.0`；本机自用保持 `127.0.0.1`。
- `FORMATFERRY_TOKEN`：接口访问令牌；浏览器端给下载链接带 token 查询参数，避免
  裸接口被直接调用。公开环境务必设置。
- `FORMATFERRY_DATA`：产物与任务数据目录，建议挂卷持久化。
- 镜像已内置上表所需的外部 CLI（FFmpeg / LibreOffice / pandoc / Ghostscript /
  poppler / Tesseract / ImageMagick 等）；`WITH_OFFICE=false` 构建可去掉
  LibreOffice 瘦身，但对应 Office 操作会如实报工具缺失。

**边界（如实说明）**：

- 纯静态托管（如 GitHub Pages）只放得下前端，没有后端进程，**不能完成转换**；
  它只能作为预览或前端分发，转换必须连到上面这样的后端服务。
- 公开后端仍是服务端执行：访客上传的文件在服务器上处理，受服务器算力、存储和
  外部 CLI 可用性限制；浏览器内零后端的 WASM 子集仍属 Phase 2（见 2.2）。

### 2.2 Phase 2：浏览器内 WASM 子集（Rust 子集已落地，浏览器胶水待接通）

Rust 侧独立 crate `crates/wasm`（`formatferry-wasm`）已把引擎中**纯 Rust、内存字节进出**
的部分实现为可编译到 `wasm32-unknown-unknown` 的子集：不碰文件系统、不调子进程。
主机单元测试通过，CI 有 wasm32 编译门禁。

| WASM 子集（已在 Rust 侧实现） | 依赖 | 说明 |
|---|---|---|
| `archive.compress`（zip / tar.gz） | zip、tar、flate2（纯 Rust） | 7z 不在子集 |
| `archive.extract`（zip / tar / gz） | 同上 | RAR / 7Z 不在子集 |
| `pdf.merge` `pdf.split` `pdf.extract_pages` `pdf.reorder` `pdf.rotate` `pdf.watermark` `pdf.decrypt` `pdf.encrypt` | lopdf（纯 Rust） | 直接改 PDF 对象树；加密为 RC4-128 |

**尚未落地（如实标注）**：

- Dart 加载 `.wasm` 的浏览器胶水（内存字节进出、结果回传）还没有在真实浏览器内接通与验证；
  前端 `WasmBackend` 当前内部全部回退到 HTTP 后端，`wasmAvailable` 恒为 `false`。
  接通后只需把可用探测改为真实结果，并在子集操作上走 WASM 执行。
- `pdf.to_text`（lopdf 回退路径）、图片格式转换/缩放/裁剪/旋转（需引入纯 Rust `image` crate）
  列入后续批次，当前不在子集内。

**浏览器内做不了、必须回退后端**：全部音视频、Office 文档、PDF 压缩/转图/抽图/提文本、
RAR/7Z 解压、OCR、当前 ImageMagick 系图片操作。

## 3. 与现有产物的关系

- `formatferry-web.tar.gz`：纯静态 PWA，可放任意静态托管（如 GitHub Pages），
  不带后端；单独托管不能转换，需连本地/局域网后端，或使用 2.1.1 的 Docker 公开服务。
- `formatferry-web-selfhost-*`：本机离线回退包，自带后端与前端，不依赖远程服务器。
- 桌面包（Linux/Windows/Android）：原生 UI + 本地 FFI 引擎，不经过浏览器。
