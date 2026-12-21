# 第三方依赖声明 · Third-Party Notices

格舟 FormatFerry 以自定义许可证 [LicenseRef-MIT-No-Claude](LICENSE) 发布。以下为它使用或调用的第三方组件。

分两类：

1. **Rust / Dart 依赖**：编译进本项目的库，许可证与作者见自动生成的清单
   [`docs/licenses-rust.md`](docs/licenses-rust.md)、[`docs/licenses-dart.md`](docs/licenses-dart.md)。
2. **外部程序**：运行时以**独立子进程**调用，不链接、不随本项目源码分发。它们各自约束你的使用与再分发。

## 外部程序

| 程序 | 用途 | 许可证 | 分发注意 |
|---|---|---|---|
| FFmpeg | 音视频转码/裁剪/合并/GIF | LGPL-2.1+（若启用 `--enable-gpl` 组件则为 GPL-2.0+） | 分发捆绑的 FFmpeg 二进制须附其许可证与源码获取方式；GPL 构建会"传染"整个 FFmpeg 二进制，但不影响以子进程方式调用它的本程序 |
| LibreOffice | Office/ODF ↔ PDF | MPL-2.0 | 可再分发，需保留许可证与修改声明；本项目不修改它 |
| Pandoc | Markdown/HTML ↔ DOCX/EPUB | GPL-2.0+ | 分发二进制需提供源码获取方式 |
| Ghostscript | PDF 压缩/加密（`pdf.encrypt` 计划） | AGPL-3.0 | ⚠️ 以子进程调用不触发 AGPL 的网络条款；但**捆绑分发** Ghostscript 需遵守 AGPL，商业分发前请评估或改用替代实现 |
| poppler-utils（`pdftoppm`/`pdftotext`） | PDF 渲染/取文本 | GPL-2.0+ | 同上，捆绑需提供源码 |
| ImageMagick | 图片转换/压缩/EXIF | ImageMagick License（Apache-2.0 兼容） | 宽松，保留声明即可 |
| Tesseract | OCR | Apache-2.0 | 宽松 |
| 7-Zip / p7zip | 7Z 解压（可选） | LGPL-2.1+（含 unRAR 限制条款） | ⚠️ unRAR 代码限制逆向工程 RAR 算法；不捆绑即无影响 |
| unar（The Unarchiver） | RAR 解压（可选） | LGPL-2.1+ | 宽松 |

本项目**不预置**上述任何二进制；`formatferry probe` 会检测本机是否可用，缺失时对应能力标记为不可用并说明原因。

## 字体

界面使用系统字体；品牌资源生成时使用 Noto Sans CJK（SIL Open Font License 1.1）作为排版参考，
未随仓库分发字体文件。

## 素材

仓库中所有图标、Logo、社交封面都由本项目脚本 `assets/branding/generate_icons.py`
从正式品牌 Logo（`assets/branding/logo-original.png`）派生，不含任何第三方图标库素材。
脚本使用的 potrace（矢量描边）与 Pillow（位图处理）均为开源库，见上方列表。
