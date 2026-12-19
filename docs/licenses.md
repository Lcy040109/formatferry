# 许可证总览

## 本项目

格舟 FormatFerry 源码以 **GPL-3.0-or-later** 发布，见仓库根目录 `LICENSE`。

选择 GPL-3.0 的原因：保证任何分发出去的修改版本仍然开源免费，同时不影响个人自用与公司内部自托管
（自托管不构成分发）。如需闭源集成，需与作者另行协商授权。

## 本项目代码 vs 第三方组件

本项目**只以子进程方式调用** FFmpeg / LibreOffice / Pandoc / Ghostscript / poppler / Tesseract 等外部程序，既不链接它们的库，也不把它们的源码并入本仓库。因此：

- 本仓库代码受 GPL-3.0-or-later 约束；
- 那些外部程序仍受各自许可证约束，它们的许可证**不会**因为被本程序调用而改变；
- 若你在安装包里**捆绑**这些程序，你需要自己满足它们的许可证（见下表"分发注意"）。

## 依赖清单

| 范围 | 数量 | 清单 |
|---|---|---|
| Rust crate（`formatferry-core` 依赖闭包） | 81 | [`licenses-rust.md`](licenses-rust.md) |
| Flutter / Dart 包（`pubspec.lock`） | 103 | [`licenses-dart.md`](licenses-dart.md) |

## 外部程序（由系统或安装包提供，不静态链接）

| 程序 | 典型许可证 | 用途 | 分发注意 |
|---|---|---|---|
| FFmpeg | LGPL-2.1+（启用 GPL 组件时为 GPL-2+） | 音视频转换、转码、GIF | 动态链接 LGPL 版可随包分发；若启用 `--enable-gpl`（x264 等）则整体按 GPL 分发 |
| LibreOffice | MPL-2.0 | Office→PDF、文档格式转换 | 可随包分发，需保留 MPL 声明与源码获取方式 |
| Pandoc | GPL-2+ | Markdown/HTML/EPUB/DOCX 互转 | 作为独立可执行程序调用；随包分发需提供源码获取途径 |
| Ghostscript | AGPL-3.0 | PDF 压缩（`pdfwrite`） | AGPL 对分发有强约束；仅自用/服务端内部使用风险较低，商用分发请评估或替换为商业授权 |
| ImageMagick | ImageMagick License（Apache-2.0 兼容） | 图片转换/压缩/裁剪 | 可分发，保留版权声明 |
| Tesseract | Apache-2.0 | OCR | 可分发；语言数据 (`tessdata`) 亦为 Apache-2.0 |
| Poppler (`pdftoppm`/`pdftotext`/`pdfimages`) | GPL-2+ | PDF 栅格化、取文本、取图 | 作为独立进程调用；随包分发需遵守 GPL |
| 7-Zip | LGPL + unRAR 限制 | 7z 压缩/解压 | 7-Zip 含 unRAR 限制条款，商用需注意 |
| unar / lsar | LGPL-2.1 | RAR/7z 解压 | 可分发 |

## 分发建议

1. 桌面安装包若追求“零外部依赖”，优先内置 **LGPL 版 FFmpeg**（动态库 + 提供替换方式），避免 GPL 传染。
2. Ghostscript（AGPL）与 Pandoc（GPL）建议由用户自行安装，安装包只做检测与提示；
   服务端 Docker 镜像内使用属于“自托管”，由部署者自行承担合规责任。
3. 无论哪种方式，请在“关于 → 开源许可证”页面保留 Flutter 自动收集的依赖许可证，并附上本目录三份清单。
