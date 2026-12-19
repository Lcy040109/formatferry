#!/usr/bin/env bash
# 构建网页产物并打包进 docker/pwa，供 Docker 镜像（compose / CI）同源托管前端。
# 用法: bash scripts/build-web-pwa.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cd ui
flutter pub get
flutter build web --release --pwa-strategy=offline-first
cd ..

rm -rf docker/pwa/*
cp -r ui/build/web/. docker/pwa/
# .gitkeep 被 rm 清掉后补回，保证空目录约定仍在。
touch docker/pwa/.gitkeep

echo "PWA 已打包到 docker/pwa/（$(find docker/pwa -type f | wc -l) 个文件）"
