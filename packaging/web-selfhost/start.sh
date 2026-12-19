#!/usr/bin/env bash
# 格舟 FormatFerry · 自包含网页包启动脚本（Linux / macOS）
#
# 本机启动内置后端并打开浏览器，默认只监听 127.0.0.1，不连接任何远程服务。
# 如需局域网其它设备访问，显式设置：FORMATFERRY_BIND=0.0.0.0:8787
set -euo pipefail

DIR="$(cd "$(dirname "$0")" && pwd)"

export FORMATFERRY_PWA_DIR="${FORMATFERRY_PWA_DIR:-$DIR/pwa}"
export FORMATFERRY_BIND="${FORMATFERRY_BIND:-127.0.0.1:8787}"
export FORMATFERRY_DATA="${FORMATFERRY_DATA:-$DIR/data}"
mkdir -p "$FORMATFERRY_DATA"

SERVER_BIN="$DIR/bin/formatferry-server"
if [ ! -x "$SERVER_BIN" ]; then
  echo "未找到后端程序：$SERVER_BIN" >&2
  exit 1
fi

cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

"$SERVER_BIN" &
SERVER_PID=$!

# 等待健康检查（最多约 10 秒）；没有 curl 时退化为固定等待。
URL="http://${FORMATFERRY_BIND}/"
if command -v curl >/dev/null 2>&1; then
  for _ in $(seq 1 30); do
    if curl -sf "$URL/api/health" >/dev/null 2>&1; then break; fi
    sleep 0.3
  done
else
  sleep 1
fi

if command -v xdg-open >/dev/null 2>&1; then
  xdg-open "$URL"
elif command -v open >/dev/null 2>&1; then
  open "$URL"
else
  echo "请在浏览器中打开：$URL"
fi

echo "FormatFerry 运行在 $URL （按 Ctrl+C 退出）"
wait "$SERVER_PID"
