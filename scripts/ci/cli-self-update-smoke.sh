#!/usr/bin/env bash
# CLI self-update 冒烟：成功幂等 + 篡改资产校验失败保留旧文件
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

# 文件布局对齐 CLI 的 file:// 规则：
#   API:  file://$TMP/base/releases/latest  → CLI 追加 /index.json
#   下载: $TMP/base/download/v2099.1.1.0000/...
API_DIR="$TMP/base/releases/latest"
DOWN_DIR="$TMP/base/download/v2099.1.1.0000"
mkdir -p "$API_DIR" "$DOWN_DIR"

printf '%s\n' '{"tag_name":"v2099.1.1.0000"}' > "$API_DIR/index.json"
cp "$ROOT/deploy/bingxi-cli.sh" "$DOWN_DIR/bingxi-cli-2099.1.1.0000.sh"
( cd "$DOWN_DIR" && sha256sum bingxi-cli-2099.1.1.0000.sh > bingxi-cli-2099.1.1.0000.sh.sha256 )

cp "$ROOT/deploy/bingxi-cli.sh" "$TMP/cli"
chmod +x "$TMP/cli"

run_update() {
    BINGXI_CLI_BASE_URL="file://$TMP/base/releases/latest" \
    BINGXI_RELEASE_BASE="file://$TMP/base/download" \
    BINGXI_CLI_PATH="$TMP/cli" \
        bash "$ROOT/deploy/bingxi-cli.sh" self-update
}

# 成功路径：更新成功，且第二次幂等（文件哈希不变）
run_update
BEFORE="$(sha256sum "$TMP/cli" | awk '{print $1}')"
run_update
AFTER="$(sha256sum "$TMP/cli" | awk '{print $1}')"
[ "$BEFORE" = "$AFTER" ] || { echo "幂等失败: $BEFORE != $AFTER" >&2; exit 1; }

# 篡改路径：校验失败，CLI 文件内容不变
printf '\n# tampered\n' >> "$DOWN_DIR/bingxi-cli-2099.1.1.0000.sh"
if run_update; then
    echo "篡改资产竟然通过校验" >&2
    exit 1
fi
[ "$BEFORE" = "$(sha256sum "$TMP/cli" | awk '{print $1}')" ] || { echo "篡改后 CLI 被修改" >&2; exit 1; }

echo "CLI self-update smoke OK"
