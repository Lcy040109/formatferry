#!/usr/bin/env bash
# 组装自包含网页回退包（Phase 1）。
# 用法: bash scripts/package-selfhost.sh <linux|windows>
# 前置：已构建出 target/release/formatferry-server[.exe] 与 ui/build/web/ 静态产物。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
PLATFORM="${1:-}"
case "$PLATFORM" in
  linux) SERVER_BIN="target/release/formatferry-server" ;;
  windows) SERVER_BIN="target/release/formatferry-server.exe" ;;
  *) echo "usage: $0 <linux|windows>" >&2; exit 1 ;;
esac

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')"
STAGE="$ROOT/dist/selfhost/formatferry-web-selfhost"
rm -rf "$ROOT/dist/selfhost"
mkdir -p "$STAGE/bin" "$STAGE/pwa" "$STAGE/data"

if [ ! -f "$SERVER_BIN" ]; then
  echo "缺少后端程序：$SERVER_BIN（先 cargo build --release -p formatferry-server）" >&2
  exit 1
fi
cp "$SERVER_BIN" "$STAGE/bin/"

if [ ! -d "ui/build/web" ]; then
  echo "缺少网页静态产物：ui/build/web（先 flutter build web --release）" >&2
  exit 1
fi
cp -r ui/build/web/. "$STAGE/pwa/"

cp packaging/web-selfhost/start.sh "$STAGE/"
cp packaging/web-selfhost/start.cmd "$STAGE/"
cp packaging/web-selfhost/README.md "$STAGE/"

chmod +x "$STAGE/start.sh" || true

mkdir -p "$ROOT/dist"
case "$PLATFORM" in
  linux)
    tar -C "$ROOT/dist/selfhost" -czf "$ROOT/dist/formatferry-web-selfhost-linux-x86_64.tar.gz" formatferry-web-selfhost
    echo "→ dist/formatferry-web-selfhost-linux-x86_64.tar.gz"
    ;;
  windows)
    # Windows 包在 Windows runner 上用 Compress-Archive 打包；这里只保证 staging 完整。
    echo "staging 完成：$STAGE"
    ;;
esac
