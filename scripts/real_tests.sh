#!/usr/bin/env bash
# 真实转换回归：对每个已实现操作跑一次真实文件，校验产出存在、非空、类型正确。
# 用法: bash scripts/real_tests.sh [--quick]
# 退出码非 0 表示有失败项（CI 可直接使用）。
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

T="./target/debug/formatferry"
FIX=".fixtures"
OUT=".out"
RESULT="$OUT/real-test-results.tsv"
# 每次从干净产物目录开始：否则上一次跑剩下的 .out 会让"本应失败"的用例
# ——例如 pdf.to_text 依赖 doc.text_to_pdf 的产物——在本地虚假通过（CI 无残留就暴露）。
rm -rf "$OUT"
mkdir -p "$OUT"
: > "$RESULT"

PASS=0
FAIL=0
SKIP=0

if [ ! -x "$T" ]; then
  echo "missing $T — run: cargo build -p formatferry-cli" >&2
  exit 1
fi
if [ ! -f "$FIX/clip-a.mp4" ]; then
  bash scripts/make_fixtures.sh "$FIX" >/dev/null
fi

record() { # name, status, detail
  printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$RESULT"
  case "$2" in
    PASS) PASS=$((PASS+1)); printf '  \033[32mPASS\033[0m %-28s %s\n' "$1" "$3" ;;
    FAIL) FAIL=$((FAIL+1)); printf '  \033[31mFAIL\033[0m %-28s %s\n' "$1" "$3" ;;
    SKIP) SKIP=$((SKIP+1)); printf '  \033[33mSKIP\033[0m %-28s %s\n' "$1" "$3" ;;
  esac
}

# run <name> <expected_ext> <cli args...>
run() {
  local name="$1"; local exts="$2"; shift 2
  local dir="$OUT/$name"
  rm -rf "$dir"; mkdir -p "$dir"
  local log="$dir/run.log"
  if ! $T convert --out "$dir" "$@" >"$log" 2>&1; then
    record "$name" FAIL "exit!=0; $(grep -E '^(ToolFailed|Unsupported|InvalidInput|InvalidOutput|Guard|Internal|Cancelled|Timeout)' "$log" | head -1)"
    # 失败时把引擎原始输出打到 stdout，CI 日志里能直接看到根因（不是"神秘失败"）
    echo "  --- $name 引擎输出（末 20 行）---"
    tail -20 "$log" | sed 's/^/  | /'
    echo "  --- end $name ---"
    return
  fi
  local produced=""
  IFS='|' read -ra _exts <<< "$exts"
  # 用数组传参，避免 *.ext 在前置 shell 里被展开成当前目录的文件名
  local -a findargs=()
  for e in "${_exts[@]}"; do
    [ ${#findargs[@]} -gt 0 ] && findargs+=(-o)
    findargs+=(-name "*.$e")
  done
  produced=$(find "$dir" -maxdepth 2 -type f \( "${findargs[@]}" \) -not -name run.log | head -1)
  if [ -z "$produced" ]; then
    record "$name" FAIL "no .$exts output"
    return
  fi
  local size
  size=$(stat -c%s "$produced")
  if [ "$size" -le 0 ]; then
    record "$name" FAIL "empty output"
    return
  fi
  record "$name" PASS "$(basename "$produced") ${size}B"
}

echo "== 图片 =="
run image.convert webp --op image.convert --in "$FIX/photo.png" --param format=webp --param quality=82
run image.compress jpg --op image.compress --in "$FIX/plasma.png" --param quality=60 --param max_dim=1024
run image.resize jpg --op image.resize --in "$FIX/photo.jpg" --param width=480
run image.crop png --op image.crop --in "$FIX/photo.png" --param x=100 --param y=50 --param width=600 --param height=400
run image.rotate png --op image.rotate --in "$FIX/photo.png" --param angle=90
run image.batch_convert webp --op image.batch_convert --in "$FIX/photo.png" --in "$FIX/plasma.png" --in "$FIX/ocr-text.png" --param format=webp --param quality=80
run image.to_pdf pdf --op image.to_pdf --in "$FIX/photo.jpg" --in "$FIX/plasma.png" --param quality=85
run image.strip_exif jpg --op image.strip_exif --in "$FIX/photo.jpg"

echo "== 文档（先跑，为 PDF 用例提供真实输入）=="
run doc.office_to_pdf pdf --op doc.office_to_pdf --in "$FIX/note.docx"
run doc.convert docx --op doc.convert --in "$FIX/note.md" --param format=docx
run doc.text_to_pdf pdf --op doc.text_to_pdf --in "$FIX/note.md"

echo "== PDF =="
FIRST_PDF=$(find "$OUT/image.to_pdf" -name '*.pdf' | head -1)
run pdf.merge pdf --op pdf.merge --in "$FIRST_PDF" --in "$FIRST_PDF"
run pdf.split pdf --op pdf.split --in "$FIRST_PDF" --param mode=each
run pdf.extract_pages pdf --op pdf.extract_pages --in "$FIRST_PDF" --param pages=1
run pdf.reorder pdf --op pdf.reorder --in "$FIRST_PDF" --param order=2,1
run pdf.rotate pdf --op pdf.rotate --in "$FIRST_PDF" --param angle=90
run pdf.watermark pdf --op pdf.watermark --in "$FIRST_PDF" --param text=DRAFT --param size=72 --param opacity=15
run pdf.compress pdf --op pdf.compress --in "$FIRST_PDF" --param level=ebook
run pdf.to_images png --op pdf.to_images --in "$FIRST_PDF" --param dpi=96
TEXT_PDF=$(find "$OUT/doc.text_to_pdf" -name '*.pdf' | head -1)
run pdf.to_text txt --op pdf.to_text --in "$TEXT_PDF"
run pdf.extract_images jpg --op pdf.extract_images --in "$FIRST_PDF"
run pdf.decrypt pdf --op pdf.decrypt --in "$FIRST_PDF" --param password=
run pdf.encrypt pdf --op pdf.encrypt --in "$FIRST_PDF" --param password=test123
ENC_PDF=$(find "$OUT/pdf.encrypt" -name '*.pdf' | head -1)
run pdf.decrypt pdf --op pdf.decrypt --in "$ENC_PDF" --param password=test123
run doc.pdf_to_pptx pptx --op doc.pdf_to_pptx --in "$FIRST_PDF" --param dpi=120
PPTX=$(find "$OUT/doc.pdf_to_pptx" -name '*.pptx' | head -1)
python3 - "$PPTX" <<'PPTXCHECK'
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1])
assert z.testzip() is None, "pptx zip corrupt"
names = set(z.namelist())
for n in ["[Content_Types].xml", "ppt/presentation.xml", "ppt/slideMasters/slideMaster1.xml", "ppt/slideLayouts/slideLayout1.xml"]:
    assert n in names, f"missing {n}"
assert any(n.startswith("ppt/slides/slide") and n.endswith(".xml") for n in names)
assert any(n.startswith("ppt/media/") for n in names)
PPTXCHECK

echo "== 音视频 =="
run media.video.convert mkv --op media.video.convert --in "$FIX/clip-a.mp4" --param format=mkv --param codec=h264 --param crf=28 --param preset=fast
run media.video.compress mp4 --op media.video.compress --in "$FIX/clip-hd.mp4" --param level=balanced --param max_height=480
run media.video.trim mp4 --op media.video.trim --in "$FIX/clip-a.mp4" --param start_secs=1 --param end_secs=3
run media.video.merge mp4 --op media.video.merge --in "$FIX/clip-a.mp4" --in "$FIX/clip-b.mp4"
run media.video.to_gif gif --op media.video.to_gif --in "$FIX/clip-a.mp4" --param fps=10 --param width=320 --param duration_secs=2
run media.audio.extract mp3 --op media.audio.extract --in "$FIX/clip-a.mp4" --param format=mp3
run media.audio.convert flac --op media.audio.convert --in "$FIX/tone.wav" --param format=flac
run media.audio.trim mp3 --op media.audio.trim --in "$FIX/tone.mp3" --param start_secs=0 --param end_secs=2
run media.audio.merge mp3 --op media.audio.merge --in "$FIX/tone.mp3" --in "$FIX/tone.flac"
run media.audio.normalize mp3 --op media.audio.normalize --in "$FIX/tone.wav" --param target=-16

run doc.pdf_to_word docx --op doc.pdf_to_word --in "$FIRST_PDF" --param dpi=120
# 注：doc.* 的生命周期在上面的“文档”段落里已跑完（必须在 PDF 段落之前）
run ebook.convert epub --op ebook.convert --in "$FIX/note.md" --param format=epub

echo "== 压缩 / OCR =="
run archive.compress zip --op archive.compress --in "$FIX/note.md" --in "$FIX/note.txt" --param format=zip
ZIP=$(find "$OUT/archive.compress" -name '*.zip' | head -1)
run archive.extract "md|txt" --op archive.extract --in "$ZIP"
run ocr.image txt --op ocr.image --in "$FIX/ocr-text.png" --param lang=eng
run ocr.pdf txt --op ocr.pdf --in "$FIRST_PDF" --param lang=eng
run ocr.searchable_pdf pdf --op ocr.searchable_pdf --in "$FIRST_PDF" --param lang=eng --param dpi=150

echo "== 安全守卫（应被拒绝）=="
guard_check() { # name, expect_fail args...
  local name="$1"; shift
  local dir="$OUT/guard-$name"; rm -rf "$dir"; mkdir -p "$dir"
  if $T convert --out "$dir" "$@" >"$dir/log" 2>&1; then
    record "guard.$name" FAIL "should have been rejected"
  else
    record "guard.$name" PASS "rejected: $(grep -Eo '(refused[^;]*|archive entry escapes[^;]*|compression ratio[^;]*|does not match[^;]*|cannot read[^;]*|unsupported[^;]*)' "$dir/log" | head -1)"
  fi
}
cp "$FIX/note.docx" "$OUT/fake.mp4"
guard_check masquerade --op media.video.convert --in "$OUT/fake.mp4"
# 真正的路径穿越威胁在压缩包条目上：条目名 ../../evil.txt 必须被拒。
python3 - "$OUT/evil.zip" <<'ZIP'
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1], 'w')
z.writestr('../../evil.txt', 'pwned')
z.writestr('ok.txt', 'fine')
z.close()
ZIP
guard_check entry_traversal --op archive.extract --in "$OUT/evil.zip"
# 压缩炸弹：100MB 全零压成约 100KB，总解压量超阈值必须被拒。
python3 - "$OUT/bomb.zip" <<'ZIP'
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_DEFLATED)
with z.open('zeros.bin', 'w') as f:
    chunk = b'\x00' * (1024 * 1024)
    for _ in range(100):
        f.write(chunk)
z.close()
ZIP
guard_check zip_bomb --op archive.extract --in "$OUT/bomb.zip"
guard_check missing_input --op image.convert --in "$FIX/../../etc/hostname"
printf 'MZ\x90\x00fake exe' > "$OUT/evil.mp3"
guard_check executable --op media.audio.convert --in "$OUT/evil.mp3"

echo
printf 'TOTAL pass=%d fail=%d skip=%d\n' "$PASS" "$FAIL" "$SKIP"
[ "$FAIL" -eq 0 ]
