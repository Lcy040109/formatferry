#!/usr/bin/env bash
# 重新生成能力矩阵、许可证清单与测试报告中的“当前环境”部分。
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cargo build -q -p formatferry-cli
./target/debug/formatferry probe --json > docs/capabilities.json
python3 scripts/gen_capabilities_doc.py
python3 scripts/gen_licenses.py
echo "docs/ 已更新"
