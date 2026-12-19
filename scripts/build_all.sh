#!/usr/bin/env bash
# 一次性构建全部可构建目标；缺 SDK 的平台会明确跳过并说明原因（不静默成功）。
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

step() { printf '\n\033[1m== %s ==\033[0m\n' "$*"; }
have() { command -v "$1" >/dev/null 2>&1; }

step "Rust: core / engines / ffi / cli / server"
cargo build --release -p formatferry-ffi -p formatferry-cli -p formatferry-server || exit 1

step "Rust 单元测试"
cargo test --workspace || exit 1

step "真实文件回归"
bash scripts/real_tests.sh || exit 1

if have flutter; then
  step "Flutter 静态分析"
  ( cd ui && flutter pub get && flutter analyze ) || exit 1

  step "Flutter Web / PWA"
  ( cd ui && flutter build web --release ) || exit 1

  if pkg-config --exists gtk+-3.0 2>/dev/null; then
    step "Flutter Linux 桌面"
    ( cd ui && flutter build linux --release ) || exit 1
    cp target/release/libformatferry.so ui/build/linux/x64/release/bundle/lib/ 2>/dev/null || true
  else
    echo "跳过 Linux 桌面：缺少 GTK3 开发包（apt install libgtk-3-dev）"
  fi
else
  echo "跳过 Flutter 构建：当前环境没有 flutter，请先安装 SDK"
fi

step "HTTP 接口冒烟"
bash scripts/api_smoke.sh || exit 1

echo -e "\n全部可构建目标完成。"
