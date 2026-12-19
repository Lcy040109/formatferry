#!/usr/bin/env bash
# 打包发布产物。当前在 Linux 上真实可用；其它平台给出对应命令并在缺失 SDK 时明确失败。
# 用法: bash scripts/package.sh [linux|web|all]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
TARGET="${1:-all}"
VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"(.*)".*/\1/')"
DIST="$ROOT/dist"
mkdir -p "$DIST"

build_rust() {
  cargo build --release -p formatferry-ffi -p formatferry-cli -p formatferry-server
}

package_linux() {
  echo "== Linux 桌面 =="
  build_rust
  ( cd ui && flutter build linux --release )
  local bundle="ui/build/linux/x64/release/bundle"
  mkdir -p "$bundle/lib"
  cp target/release/libformatferry.so "$bundle/lib/"
  # 注意：Flutter 可执行文件本身就叫 formatferry，命令行工具必须放进 bin/ 且改名，
  # 否则会直接把 GUI 二进制覆盖掉（曾真实踩坑）。
  mkdir -p "$bundle/bin"
  cp target/release/formatferry "$bundle/bin/formatferry-cli"
  cp target/release/formatferry-server "$bundle/bin/formatferry-server"
  cp README.md LICENSE "$bundle/"
  mkdir -p "$bundle/docs" && cp docs/*.md "$bundle/docs/"
  tar -C "$(dirname "$bundle")" -czf "$DIST/formatferry-$VERSION-linux-x86_64.tar.gz" "$(basename "$bundle")"
  echo "→ $DIST/formatferry-$VERSION-linux-x86_64.tar.gz"
}

package_web() {
  echo "== Web / PWA =="
  ( cd ui && flutter build web --release --pwa-strategy=offline-first )
  tar -C ui/build -czf "$DIST/formatferry-$VERSION-web.tar.gz" web
  echo "→ $DIST/formatferry-$VERSION-web.tar.gz"
  mkdir -p docker/pwa && rm -rf docker/pwa/* && cp -r ui/build/web/. docker/pwa/
}

case "$TARGET" in
  linux) package_linux ;;
  web) package_web ;;
  all) package_web; package_linux ;;
  *) echo "usage: $0 [linux|web|all]" >&2; exit 1 ;;
esac
