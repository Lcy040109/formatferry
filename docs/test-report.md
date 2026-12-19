# FormatFerry 真实转换测试报告

执行时间：2026-12-19 14:54（云主机 Ubuntu 22.04，2 核 / 3.9 GiB）

## 测试环境

| 项目 | 值 |
|---|---|
| OS | Ubuntu 22.04.5 LTS |
| CPU / 内存 | 2 核 / 3.9 GiB |
| Rust | cargo 1.100.1（stable） |
| Flutter / Dart | 3.50.3 / 3.14.3 |
| FFmpeg | 4.4.2-0ubuntu0.22.04.1 |
| ImageMagick | 6.9.11-60（v6，用 `convert`） |
| LibreOffice | 7.3.7.2 |
| Pandoc | 3.1.8 |
| Tesseract | 4.1.1 |

## 结果总览

- 真实文件用例：**47**
- 通过：**47**　失败：**0**

所有用例的素材由 `scripts/make_fixtures.sh` 现场生成（真实编码的视频/音频、真实 LibreOffice 文档、真实 PNG/JPEG），通过 `formatferry convert` 走完整链路：输入守卫 → 引擎执行 → 产物校验 → 落盘。产物校验规则在 `crates/core/src/runner.rs::verify_outputs`：必须在输出目录内、存在、非空、不超限、不覆盖输入。

## 逐项结果

| 用例 | 结果 | 产物 / 拒绝原因 |
|---|---|---|
| `image.convert` | ✅ PASS | photo-converted-20261219-064934.webp 8072B |
| `image.compress` | ✅ PASS | plasma-compressed-20261219-064936.jpg 36075B |
| `image.resize` | ✅ PASS | photo-resized-20261219-064937.jpg 9059B |
| `image.crop` | ✅ PASS | photo-cropped-20261219-064938.png 17889B |
| `image.rotate` | ✅ PASS | photo-rotated-20261219-064939.png 30584B |
| `image.batch_convert` | ✅ PASS | photo-batch001-20261219-064940.webp 7970B |
| `image.to_pdf` | ✅ PASS | photo-album-20261219-064943.pdf 110852B |
| `image.strip_exif` | ✅ PASS | photo-clean-20261219-064944.jpg 39208B |
| `pdf.merge` | ✅ PASS | photo-album-20261219-064943-merged-20261219-064945.pdf 221530B |
| `pdf.split` | ✅ PASS | photo-album-20261219-064943-part001-20261219-064946.pdf 110852B |
| `pdf.extract_pages` | ✅ PASS | photo-album-20261219-064943-extracted-20261219-064947.pdf 110852B |
| `pdf.reorder` | ✅ PASS | photo-album-20261219-064943-reordered-20261219-064948.pdf 110852B |
| `pdf.rotate` | ✅ PASS | photo-album-20261219-064943-rotated-20261219-064949.pdf 110878B |
| `pdf.watermark` | ✅ PASS | photo-album-20261219-064943-watermarked-20261219-064950.pdf 111418B |
| `pdf.compress` | ✅ PASS | photo-album-20261219-064943-compressed-20261219-064952.pdf 112881B |
| `pdf.to_images` | ✅ PASS | photo-album-20261219-064943-page001-20261219-064953.png 17047B |
| `pdf.to_text` | ✅ PASS | note-pdf-20261219-064900-text-20261219-064954.txt 348B |
| `pdf.extract_images` | ✅ PASS | photo-album-20261219-064943-image001-20261219-064955.jpg 29571B |
| `pdf.decrypt` | ✅ PASS | photo-album-20261219-064943-unlocked-20261219-064956.pdf 110858B |
| `pdf.encrypt` | ✅ PASS | photo-album-20261219-134212-encrypted-20261219-134245.pdf 112033B |
| `pdf.decrypt`（加密件回解） | ✅ PASS | photo-album-20261219-134212-encrypted-20261219-134245-unlocked-20261219-134246.pdf 111836B |
| `media.video.convert` | ✅ PASS | clip-a-convert-20261219-064957.mkv 67842B |
| `media.video.compress` | ✅ PASS | clip-hd-compressed-20261219-064959.mp4 581059B |
| `media.video.trim` | ✅ PASS | clip-a-trim-20261219-065004.mp4 58926B |
| `media.video.merge` | ✅ PASS | clip-a-merged-20261219-065006.mp4 185076B |
| `media.video.to_gif` | ✅ PASS | clip-a-anim-20261219-065008.gif 95976B |
| `media.audio.extract` | ✅ PASS | clip-a-extracted-20261219-065010.mp3 121773B |
| `media.audio.convert` | ✅ PASS | tone-converted-20261219-065011.flac 44337B |
| `media.audio.trim` | ✅ PASS | tone-trimmed-20261219-065012.mp3 49572B |
| `media.audio.merge` | ✅ PASS | tone-merged-20261219-065014.mp3 121581B |
| `media.audio.normalize` | ✅ PASS | tone-normalized-20261219-065015.mp3 73197B |
| `doc.office_to_pdf` | ✅ PASS | note-pdf-20261219-065025.pdf 19685B |
| `doc.convert` | ✅ PASS | note-converted-20261219-065026.docx 10370B |
| `doc.text_to_pdf` | ✅ PASS | note-pdf-20261219-065035.pdf 19685B |
| `doc.pdf_to_word` | ✅ PASS | photo-album-20261219-064943-word-20261219-065037.docx 761877B |
| `doc.pdf_to_pptx` | ✅ PASS | photo-album-20261219-134212-slides-20261219-134248.pptx 766973B |
| `ebook.convert` | ✅ PASS | note-converted-20261219-065038.epub 5303B |
| `archive.compress` | ✅ PASS | note-archive-20261219-065039.zip 509B |
| `archive.extract` | ✅ PASS | note.md 313B |
| `ocr.image` | ✅ PASS | ocr-text-ocr001-20261219-065042.txt 17B |
| `ocr.pdf` | ✅ PASS | photo-album-20261219-064943-ocr-20261219-065048.txt 45B |
| `ocr.searchable_pdf` | ✅ PASS | photo-album-20261219-064943-searchable-20261219-065052.pdf 183B |
| `guard.masquerade` | ✅ PASS | rejected: does not match extension .mp4: /home/user/Doubao/chats/38461090032085762/formatferry/.out/fake.mp4 |
| `guard.entry_traversal` | ✅ PASS | rejected: archive entry escapes target directory: ../../evil.txt |
| `guard.zip_bomb` | ✅ PASS | rejected: compression ratio 1028:1 exceeds limit (possible zip bomb) |
| `guard.missing_input` | ✅ PASS | rejected: cannot read .fixtures/../../etc/hostname: No such file or directory (os error 2) |
| `guard.executable` | ✅ PASS | rejected: refused executable or script input (pe): /home/user/Doubao/chats/38461090032085762/formatferry/.out/evil.mp3 |

## 安全守卫的四个真实攻击样例

| 用例 | 构造 | 行为 |
|---|---|---|
| `guard.masquerade` | 把 .docx 改名成 .mp4 | 魔数与扩展名不符 → 直接拒绝 |
| `guard.entry_traversal` | 压缩包内含 `../../evil.txt` 条目 | 解压前扫描 `enclosed_name()` → 拒绝，不落盘到上级目录 |
| `guard.zip_bomb` | 100 MB 全零压成约 100 KB（1028:1） | 总解压量/压缩比超阈值 → 拒绝 |
| `guard.missing_input` | 引用了不存在的路径 | 读文件失败 → 明确报 `cannot read ...` |
| `guard.executable` | 伪造 PE 头命名为 .mp3 | 识别为可执行文件 → 拒绝 |

## 失败项

本轮 0 失败。历史上暴露的问题与修复记录：

1. **`pdf.to_text` 取不到文字**：lopdf 对 LibreOffice 生成的子集字体缺 ToUnicode 映射，改为优先 `pdftotext`，失败再回落 lopdf。
2. **引擎切工作目录后相对输入路径失效**：`runner::execute` 入口统一 canonicalize 输入与输出目录。
3. **Dart 收不到进度回调**：`NativeCallable.listener` 必须建在主 isolate，工作 isolate 只跑同步 FFI。
4. **Linux 首屏崩溃**（`Null check operator used on a null value`）：启动页 `Scaffold` 没有 `MaterialApp` 祖先，已修并加回归测试。
5. **打包覆盖 GUI 二进制**：CLI 与 Flutter 可执行文件同名 `formatferry`，已改为放进 `bin/formatferry-cli`。
6. **引擎版本号显示整行版权声明**：改为提取版本数字（`FFmpeg 4.4.2`），并加单测。

## 其他自动化测试

| 测试 | 规模 | 结果 |
|---|---|---|
| `cargo test --workspace` | 18 个 Rust 单测（core/engines/ffi，含版本号解析） | 全部通过 |
| `scripts/ffi_smoke.py` | C ABI 真实转换 + 进度 + 失败路径 | 通过（release 与 debug 两种 .so 各跑一次） |
| `ui/test/local_engine_test.dart` | Dart→FFI→Rust 真实转换、魔数校验、100% 进度、失败路径 | 3 通过 |
| `ui/test/widget_test.dart` | 真实能力渲染、中英切换、启动页回归 | 3 通过 |
| `scripts/api_smoke.sh` | 鉴权 401/200、capabilities、multipart 提交、轮询、下载、取消 | 7/7 通过 |
| Linux 桌面实机 | Xvfb 下启动 release 包，截图见 `docs/screenshots/` | 正常渲染，无异常日志 |

## 产物体积（release，LTO + strip）

| 产物 | debug | release |
|---|---|---|
| `formatferry`（CLI） | 74 MB | 3.7 MB |
| `libformatferry.so`（FFI） | 48 MB | 2.9 MB |
| `formatferry-server` | — | 4.3 MB |
| Linux 桌面整包（tar.gz） | — | 16 MB |
| Web / PWA（tar.gz） | — | 14 MB |

## 尚未覆盖（诚实清单）

- 并发压力测试、超大文件（>1 GB）、HEIC/AVIF/SVG 的真实转换、RAR 真实解压、Windows 路径与中文文件名。
- 移动端通知、后台任务、mDNS 局域网发现尚未实现。
- Docker 镜像未在本机构建（环境无 Docker daemon），Dockerfile 仅做静态审阅 + CI 配置。
- Android/iOS/Windows/macOS 安装包需要在对应 SDK 环境构建，当前环境无法产出。

## 复现方式

```bash
bash scripts/make_fixtures.sh     # 生成 15 个真实素材
bash scripts/real_tests.sh        # 跑全部用例，结果写入 .out/real-test-results.tsv
bash scripts/api_smoke.sh         # HTTP 接口冒烟
python3 scripts/ffi_smoke.py      # FFI 冒烟
cd ui && FORMATFERRY_LIB=$PWD/../target/release/libformatferry.so flutter test
```
