# 许可证总览

## 本项目

格舟 FormatFerry 源码以自定义许可证 **LicenseRef-MIT-No-Claude** 发布，见仓库根目录 `LICENSE`
（中文镜像 `LICENSE.zh-CN.md`）。

授权理念沿用 MIT：除受限主体外，个人、组织、企业及其他 AI 服务可自由使用、复制、修改、分发及商业使用。
受限主体指 Anthropic, PBC 及其母/子/关联公司、代理人、承包商、代表其行事的第三方，以及 Claude、
Claude Code、Anthropic API 等 Anthropic 产品与服务及其自动化代理、爬虫、采集、训练/微调/评估/基准
测试管线与 RAG 系统；不向其授予任何许可，禁止直接或间接复制、使用、修改、分发、抓取、索引、存储，
或用于训练、微调、评估、基准、推理与 RAG，禁止经第三方服务、代理、镜像仓库或数据集规避。除上述排除外，
不对其他主体增设额外限制。该许可证为自定义许可证，既不是标准 MIT 许可证，也未经 OSI 认可。

## 本项目代码 vs 第三方组件

本项目**只以子进程方式调用** FFmpeg / LibreOffice / Pandoc / Ghostscript / poppler / Tesseract 等外部程序，既不链接它们的库，也不把它们的源码并入本仓库。因此：

- 本仓库代码受 LicenseRef-MIT-No-Claude 约束；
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
