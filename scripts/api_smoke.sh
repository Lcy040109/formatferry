#!/usr/bin/env bash
# HTTP 接口真实验证：鉴权、能力矩阵、multipart 提交、进度、下载、取消。
# 用法：bash scripts/api_smoke.sh [server-binary]
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

BIN="${1:-./target/debug/formatferry-server}"
PORT="${PORT:-8799}"
TOKEN="smoke-token-$$"
DATA="$(mktemp -d /tmp/formatferry-api-XXXXXX)"
LOG="$DATA/server.log"
PASS=0
FAIL=0

if [ ! -x "$BIN" ]; then
  echo "missing $BIN — run: cargo build -p formatferry-server" >&2
  exit 1
fi

cleanup() {
  [ -n "${SRV_PID:-}" ] && kill "$SRV_PID" 2>/dev/null
  wait 2>/dev/null
  rm -rf "$DATA"
}
trap cleanup EXIT

ok()   { PASS=$((PASS+1)); printf '  \033[32mPASS\033[0m %s\n' "$1"; }
bad()  { FAIL=$((FAIL+1)); printf '  \033[31mFAIL\033[0m %s\n' "$1"; }

FORMATFERRY_DATA="$DATA" FORMATFERRY_BIND="127.0.0.1:$PORT" FORMATFERRY_TOKEN="$TOKEN" \
  "$BIN" >"$LOG" 2>&1 &
SRV_PID=$!

for _ in $(seq 1 40); do
  curl -s -o /dev/null "http://127.0.0.1:$PORT/api/health" && break
  sleep 0.25
done

echo "== 鉴权 =="
code=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/api/health")
[ "$code" = "401" ] && ok "无 token 被拒绝 (401)" || bad "无 token 返回 $code，应为 401"

code=$(curl -s -o /dev/null -w '%{http_code}' -H "Authorization: Bearer $TOKEN" \
  "http://127.0.0.1:$PORT/api/health")
[ "$code" = "200" ] && ok "正确 token 通过" || bad "正确 token 返回 $code"

echo "== 能力矩阵 =="
caps=$(curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/api/capabilities")
python3 - "$caps" <<'PY' && ok "能力矩阵 JSON 可解析且操作数 > 0" || bad "能力矩阵异常"
import json,sys
d=json.loads(sys.argv[1])
assert d['counts']['operations']>0
assert len(d['engines'])>=6
PY

echo "== 提交真实任务 =="
if [ ! -f .fixtures/photo.png ]; then bash scripts/make_fixtures.sh .fixtures >/dev/null; fi
resp=$(curl -s -H "Authorization: Bearer $TOKEN" \
  -F 'spec={"op":"image.convert","params":{"format":"webp","quality":80}}' \
  -F "file=@.fixtures/photo.png" \
  "http://127.0.0.1:$PORT/api/jobs")
JOB=$(printf '%s' "$resp" | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])" 2>/dev/null)
[ -n "${JOB:-}" ] && ok "任务已创建 $JOB" || { bad "创建任务失败: $resp"; }

state=""
for _ in $(seq 1 40); do
  state=$(curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/api/jobs/$JOB" \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['state'])" 2>/dev/null)
  [ "$state" = "succeeded" ] || [ "$state" = "failed" ] && break
  sleep 0.5
done
[ "$state" = "succeeded" ] && ok "任务真实完成 (succeeded)" || bad "任务状态 $state"

curl -s -H "Authorization: Bearer $TOKEN" -o "$DATA/out.bin" \
  "http://127.0.0.1:$PORT/api/jobs/$JOB/files/0"
size=$(stat -c%s "$DATA/out.bin" 2>/dev/null || echo 0)
if [ "$size" -gt 1000 ] && [ "$(head -c4 "$DATA/out.bin")" = "RIFF" ]; then
  ok "下载产物 ${size}B，RIFF/WEBP 头正确"
else
  bad "下载产物异常 (${size}B)"
fi

echo "== 取消 =="
resp=$(curl -s -H "Authorization: Bearer $TOKEN" \
  -F 'spec={"op":"media.video.compress","params":{"level":"balanced"}}' \
  -F "file=@.fixtures/clip-hd.mp4" \
  "http://127.0.0.1:$PORT/api/jobs")
JOB2=$(printf '%s' "$resp" | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])" 2>/dev/null)
sleep 0.4
curl -s -X POST -H "Authorization: Bearer $TOKEN" \
  "http://127.0.0.1:$PORT/api/jobs/$JOB2/cancel" >/dev/null
sleep 2
state=$(curl -s -H "Authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/api/jobs/$JOB2" \
  | python3 -c "import json,sys;print(json.load(sys.stdin)['state'])" 2>/dev/null)
case "$state" in
  cancelled|failed) ok "取消生效，最终状态 $state" ;;
  succeeded) bad "取消太慢，任务已完成（不算错误但超出断言）" ;;
  *) bad "取消后状态仍为 $state" ;;
esac

echo
printf 'API smoke: pass=%d fail=%d\n' "$PASS" "$FAIL"
[ "$FAIL" -eq 0 ]
