# 网页端独立使用：混合架构与边界

> 状态：Phase 1（本地回退包）已随版本发布；Phase 2（浏览器内 WASM 子集）为规划项，
> 未完成的能力不会在界面里假装可用。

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

### 2.2 Phase 2：浏览器内 WASM 子集（规划，未落地）

把引擎中**纯 Rust** 的部分编译为 WASM，在浏览器内存里完成，不需要任何后端：

| WASM 子集（候选） | 依赖 | 说明 |
|---|---|---|
| `archive.compress`（zip / tar.gz） | zip、tar、flate2（纯 Rust） | 7z 不在子集 |
| `archive.extract`（zip / tar.gz） | 同上 | RAR / 7Z 不在子集 |
| `pdf.merge` `pdf.split` `pdf.extract_pages` `pdf.reorder` `pdf.rotate` `pdf.watermark` `pdf.decrypt` | lopdf（纯 Rust） | 直接改 PDF 对象树 |
| `pdf.to_text`（lopdf 回退路径） | lopdf | 文本提取质量低于 poppler，复杂子集字体可能取不到 |
| 图片格式转换/缩放/裁剪/旋转（第二期） | 需引入纯 Rust `image` crate | 当前实现走 ImageMagick CLI，不在第一批 |

**浏览器内做不了、必须回退后端**：全部音视频、Office 文档、PDF 压缩/转图/抽图、
RAR/7Z 解压、OCR、当前 ImageMagick 系图片操作；`pdf.encrypt`（RC4-128）已在后端实现，
但暂未纳入浏览器内 WASM 子集。

## 3. 与现有产物的关系

- `formatferry-web.tar.gz`：纯静态 PWA，可放任意静态托管（如 GitHub Pages），
  不带后端；转换需连本地/局域网后端。
- `formatferry-web-selfhost-*`：本机离线回退包，自带后端与前端，不依赖远程服务器。
- 桌面包（Linux/Windows/Android）：原生 UI + 本地 FFI 引擎，不经过浏览器。
