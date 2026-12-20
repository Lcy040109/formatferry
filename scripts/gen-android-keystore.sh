#!/usr/bin/env bash
# 生成 Android release keystore 与本地签名配置（密钥均已在 .gitignore，不会入库）。
# 用法: bash scripts/gen-android-keystore.sh [别名]
# 密码可先用环境变量提供：FF_STORE_PASSWORD / FF_KEY_PASSWORD；未提供则交互式输入。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
DIR="ui/android"
KS="$DIR/release.keystore"
ALIAS="${1:-formatferry}"

STORE_PASS="${FF_STORE_PASSWORD:-}"
KEY_PASS="${FF_KEY_PASSWORD:-}"

if [ -z "$STORE_PASS" ]; then
    read -r -s -p "Keystore 密码: " STORE_PASS
    echo
    read -r -s -p "Key 密码（留空则与 keystore 密码相同）: " KEY_PASS
    echo
    [ -z "$KEY_PASS" ] && KEY_PASS="$STORE_PASS"
fi
[ -z "$KEY_PASS" ] && KEY_PASS="$STORE_PASS"

if [ -e "$KS" ]; then
    echo "已存在 $KS，未覆盖。如需重建请先手动删除。" >&2
    exit 1
fi

keytool -genkeypair -v \
    -keystore "$KS" \
    -alias "$ALIAS" \
    -keyalg RSA -keysize 2048 -validity 9125 \
    -storepass "$STORE_PASS" \
    -keypass "$KEY_PASS" \
    -dname "CN=FormatFerry, OU=Release, O=FormatFerry, C=CN"

cat > "$DIR/android-signing.properties" <<EOF
FF_KEYSTORE_FILE=release.keystore
FF_STORE_PASSWORD=$STORE_PASS
FF_KEY_ALIAS=$ALIAS
FF_KEY_PASSWORD=$KEY_PASS
EOF

echo "已生成 $KS 与 $DIR/android-signing.properties（均已 gitignore，请勿提交）。"
echo "上架前请妥善备份 keystore 与密码：丢失后无法升级已发布应用。"
