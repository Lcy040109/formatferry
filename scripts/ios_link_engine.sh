#!/usr/bin/env bash
# iOS 引擎接入：把 Rust 编成静态库并生成 xcconfig，供 Xcode 工程链接。
#
# iOS 不允许随意加载动态库（且 App Store 审核严格），所以 iOS 走"静态库 + DynamicLibrary.process()"。
# 用法（在 macOS 上）：
#   rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
#   bash scripts/ios_link_engine.sh
# 然后把 ui/ios/Engine.xcconfig 引入 Runner target 的配置（或在 Xcode 里设置 OTHER_LDFLAGS / LIBRARY_SEARCH_PATHS）。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
OUT="ui/ios/engine"
mkdir -p "$OUT"

build() { # target, outname
  local target="$1" name="$2"
  echo "== cargo build --release --target $target =="
  cargo build --release -p formatferry-ffi --target "$target"
  cp "target/$target/release/libformatferry.a" "$OUT/$name.a"
}

build aarch64-apple-ios libformatferry-ios-arm64.a
build aarch64-apple-ios-sim libformatferry-ios-sim-arm64.a
build x86_64-apple-ios libformatferry-ios-sim-x64.a

lipo -create "$OUT/libformatferry-ios-sim-arm64.a" "$OUT/libformatferry-ios-sim-x64.a" \
  -output "$OUT/libformatferry-ios-simulator.a"
rm -f "$OUT/libformatferry-ios-sim-arm64.a" "$OUT/libformatferry-ios-sim-x64.a"

cat > ui/ios/Engine.xcconfig <<XCCONFIG
// 由 scripts/ios_link_engine.sh 生成：把 Rust 引擎静态链接进 Runner。
LIBRARY_SEARCH_PATHS = \$(inherited) \$(SRCROOT)/engine
OTHER_LDFLAGS = \$(inherited) -lformatferry-ios-arm64 -lformatferry-ios-simulator
XCCONFIG

echo "已生成 $OUT/*.a 与 ui/ios/Engine.xcconfig"
echo "在 Xcode 的 Runner target → Info → Configurations 选择 Engine.xcconfig，"
echo "并确认 Build Settings 里 Other Linker Flags 含 -lformatferry-ios-arm64 -lformatferry-ios-simulator。"
