#!/usr/bin/env bash
# 生成本仓库真实测试用的素材（全部本地合成，不含任何用户文件）。
# 用法: bash scripts/make_fixtures.sh [输出目录，默认 .fixtures]
set -euo pipefail

OUT="${1:-.fixtures}"
mkdir -p "$OUT"

echo "== video =="
# 5 秒、640x360、30fps，带 440Hz 音轨
ffmpeg -v error -y -f lavfi -i "testsrc=size=640x360:rate=30:duration=5" \
  -f lavfi -i "sine=frequency=440:duration=5" \
  -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$OUT/clip-a.mp4"
# 4 秒、480x270、25fps，用于验证合并时的缩放统一
ffmpeg -v error -y -f lavfi -i "testsrc=size=480x270:rate=25:duration=4" \
  -f lavfi -i "sine=frequency=660:duration=4" \
  -c:v libx264 -pix_fmt yuv420p -c:a aac -shortest "$OUT/clip-b.mp4"
# 8 秒、1280x720，用于压缩对比
ffmpeg -v error -y -f lavfi -i "testsrc2=size=1280x720:rate=30:duration=8" \
  -f lavfi -i "sine=frequency=330:duration=8" \
  -c:v libx264 -crf 18 -pix_fmt yuv420p -c:a aac -shortest "$OUT/clip-hd.mp4"

echo "== audio =="
ffmpeg -v error -y -f lavfi -i "sine=frequency=440:duration=3" "$OUT/tone.wav"
ffmpeg -v error -y -f lavfi -i "sine=frequency=880:duration=3" -c:a libmp3lame -b:a 192k "$OUT/tone.mp3"
ffmpeg -v error -y -f lavfi -i "sine=frequency=550:duration=2" -c:a flac "$OUT/tone.flac"

echo "== images =="
# ImageMagick 6 默认字体名是 helvetica/DejaVu-Sans，最小化容器或 runner 上可能一个都找不到，
# 会直接报 "unable to read font `helvetica'" 并中断。这里显式挑一个存在的 ttf。
FONT_ARGS=()
for f in /usr/share/fonts/truetype/dejavu/DejaVuSans.ttf \
         /usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf \
         /usr/share/fonts/dejavu/DejaVuSans.ttf; do
  if [ -f "$f" ]; then FONT_ARGS=(-font "$f"); break; fi
done
convert -size 1200x800 gradient:'#0d3b4f-#1fbfa6' \
  -gravity center "${FONT_ARGS[@]}" -pointsize 64 -fill white -annotate 0 "FormatFerry" "$OUT/photo.png"
convert "$OUT/photo.png" -quality 90 "$OUT/photo.jpg"
convert -size 800x600 plasma:'#ff8800-#0044ff' "$OUT/plasma.png"
convert -size 400x300 xc:'#f2f5f7' -fill '#0d3b4f' "${FONT_ARGS[@]}" -pointsize 40 \
  -gravity center -annotate 0 "OCR SAMPLE 2026" "$OUT/ocr-text.png"

echo "== document =="
cat > "$OUT/note.md" <<'MD'
# FormatFerry 文档转换测试

这是一个**真实**的 Markdown 文件，用于验证 Pandoc 与 LibreOffice 的转换链路。

## 列表

- 第一项
- 第二项
- 第三项

| 格式 | 方向 | 说明 |
| --- | --- | --- |
| DOCX | → PDF | 由 LibreOffice 排版 |
| MD | → DOCX | 由 Pandoc 转换 |
MD

printf '纯文本测试\n第二行：Hello FormatFerry\n' > "$OUT/note.txt"

# docx / html / rtf 由 Pandoc 生成。UI 侧的测试只需要 note.txt 与 photo.png，
# 所以这里允许在没装 Pandoc 的环境（例如只跑 flutter test 的精简 job）跳过，
# 但必须显式告警，避免“素材缺失”被误当成“转换通过”。
if command -v pandoc >/dev/null 2>&1; then
  pandoc "$OUT/note.md" -o "$OUT/note.docx"
  pandoc "$OUT/note.md" -s -o "$OUT/note.html"
  pandoc "$OUT/note.md" -s -o "$OUT/note.rtf"
else
  echo "!! 未找到 pandoc，跳过 note.docx / note.html / note.rtf（只影响文档类用例）"
fi

echo "== pdf =="
# 由图片生成多页 PDF（走本仓库自己的引擎，避免依赖外部 PDF 库）
echo "fixtures ready in $OUT"
ls -lh "$OUT"
