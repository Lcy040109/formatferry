# 能力矩阵（自动生成）

> 生成时间：2026-12-19 14:54 · 平台 `linux/x86_64` · FormatFerry 0.1.1

共 **45** 个操作，**39** 个在当前机器可用，**6** 个不可用（原因见下表，不隐藏、不降级冒充）。

## 引擎

| 引擎 | 状态 | 版本 / 原因 | 可暂停 |
|---|---|---|---|
| `ffmpeg` | ✅ 可用 | 4.4.2 | 否 |
| `imagemagick` | ✅ 可用 | 6.9.11 | 否 |
| `pdf` | ✅ 可用 | lopdf 0.1.0 | 否 |
| `document` | ✅ 可用 | 7.3.7.2 | 否 |
| `archive` | ✅ 可用 | zip/tar (rust) + optional 7z/unar | 否 |
| `tesseract` | ✅ 可用 | 4.1.1 | 否 |

## 操作

| 操作 | 分类 | 引擎 | 输入 | 输出 | 状态 |
|---|---|---|---|---|---|
| `media.video.compress` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | mp4 | ✅ 可用 |
| `media.video.convert` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | mp4 | ✅ 可用 |
| `media.video.hardware_encode` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | mp4 | 🚧 开发中 |
| `media.video.merge` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | mp4 | ✅ 可用 |
| `media.video.to_gif` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | gif | ✅ 可用 |
| `media.video.trim` | video | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v | mp4 | ✅ 可用 |
| `media.audio.convert` | audio | ffmpeg | mp3, wav, flac, aac, m4a, ogg, opus, wma, aiff | mp3 | ✅ 可用 |
| `media.audio.extract` | audio | ffmpeg | mp4, mkv, avi, mov, wmv, flv, webm, ts, m4v, mp3, wav, flac, aac, m4a, ogg, opus, wma, aiff | mp3 | ✅ 可用 |
| `media.audio.merge` | audio | ffmpeg | mp3, wav, flac, aac, m4a, ogg, opus, wma, aiff | mp3 | ✅ 可用 |
| `media.audio.normalize` | audio | ffmpeg | mp3, wav, flac, aac, m4a, ogg, opus, wma, aiff | mp3 | ✅ 可用 |
| `media.audio.trim` | audio | ffmpeg | mp3, wav, flac, aac, m4a, ogg, opus, wma, aiff | mp3 | ✅ 可用 |
| `image.batch_convert` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | jpg | ✅ 可用 |
| `image.compress` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | jpg | ✅ 可用 |
| `image.convert` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | jpg | ✅ 可用 |
| `image.crop` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | png | ✅ 可用 |
| `image.resize` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | png | ✅ 可用 |
| `image.rotate` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | png | ✅ 可用 |
| `image.strip_exif` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | jpg | ✅ 可用 |
| `image.to_pdf` | image | imagemagick | jpg, jpeg, png, webp, gif, bmp, tif, tiff, ico, heic, heif, avif, svg | pdf | ✅ 可用 |
| `pdf.compress` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.decrypt` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.encrypt` | pdf | pdf | pdf | pdf | 🚧 开发中 |
| `pdf.extract_images` | pdf | pdf | pdf | png | ✅ 可用 |
| `pdf.extract_pages` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.merge` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.reorder` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.rotate` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.split` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `pdf.to_images` | pdf | pdf | pdf | png | ✅ 可用 |
| `pdf.to_text` | pdf | pdf | pdf | txt | ✅ 可用 |
| `pdf.watermark` | pdf | pdf | pdf | pdf | ✅ 可用 |
| `doc.convert` | document | document | md, markdown, html, htm, docx, odt, rtf, txt, epub, fb2, org, rst | docx | ✅ 可用 |
| `doc.office_to_pdf` | document | document | doc, docx, xls, xlsx, ppt, pptx, odt, ods, odp, rtf, txt, csv | pdf | ✅ 可用 |
| `doc.pdf_to_excel` | document | document | pdf | xlsx | 🚧 开发中 |
| `doc.pdf_to_ppt` | document | document | pdf | pptx | 🚧 开发中 |
| `doc.pdf_to_pptx` | document | document | pdf | pptx | 🚧 开发中 |
| `doc.pdf_to_word` | document | document | pdf | docx | ✅ 可用 |
| `doc.text_to_pdf` | document | document | txt, md, markdown, html, htm, rtf | pdf | ✅ 可用 |
| `ebook.convert` | ebook | document | epub, fb2, md, html, txt | epub | ✅ 可用 |
| `archive.compress` | archive | archive | * | zip | ✅ 可用 |
| `archive.extract` | archive | archive | zip, tar, gz, rar, 7z | zip | ✅ 可用 |
| `ocr.handwriting` | ocr | tesseract | png, jpg, jpeg, tif, tiff, bmp, webp | txt | 🚧 开发中 |
| `ocr.image` | ocr | tesseract | png, jpg, jpeg, tif, tiff, bmp, webp | txt | ✅ 可用 |
| `ocr.pdf` | ocr | tesseract | pdf | txt | ✅ 可用 |
| `ocr.searchable_pdf` | ocr | tesseract | pdf | pdf | ✅ 可用 |

## 不可用项与真实原因

| 操作 | 状态 | 原因（中文） |
|---|---|---|
| `media.video.hardware_encode` | planned | VAAPI / VideoToolbox / MediaCodec 需要按平台分别接入与真机验证，尚未实现（不会静默降级为软件编码）。 |
| `pdf.encrypt` | planned | lopdf 只提供解密，写入 AES-256 需要自实现安全处理器，未完成前不提供半成品。 |
| `doc.pdf_to_excel` | planned | 需要表格版面分析 + 单元格重建，当前仅能提供 PDF→文本/OCR；不做“看起来像 Excel 的图片”。 |
| `doc.pdf_to_ppt` | planned | 矢量对象逐层还原需要完整 PDF 图形模型映射，暂缓；避免产出错位的假 PPT。 |
| `doc.pdf_to_pptx` | planned | 需要生成含母版与版式的 OOXML 演示文稿，正在实现；在可用前不会以其它格式冒充。 |
| `ocr.handwriting` | planned | Tesseract 对手写体几乎不可用；需要专门的识别模型，暂不提供以免误导。 |

---

重新生成：`bash scripts/gen_docs.sh`。
