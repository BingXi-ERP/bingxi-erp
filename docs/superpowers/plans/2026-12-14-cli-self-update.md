# CLI 自更新与配套资产发布 实现计划

> **给执行智能体：** 必用子技能：推荐 `superpowers:subagent-driven-development`，或 `superpowers:executing-plans`；按任务逐个实现。步骤用复选框（`- [ ]`）跟踪。

**目标：** 让服务器上的 `bingxi` CLI 能一句 `bingxi self-update` 安全自更新，并让 CI 检查 CLI、把 CLI 作为独立资产发布到 GitHub Release。**小程序源码包资产（任务 5）已于 2026-12-24 随小程序整体下线作废（用户裁定：项目只保留手机端与 Web 端），不再实施。**

**架构：** 把 CLI 从 `deploy.sh` 的 heredoc 抽成 `deploy/bingxi-cli.sh` 一等文件；CLI 通过 GitHub Release 的独立 `bingxi-cli-<ver>.sh` + SHA-256 资产自更新，下载校验后原子替换；CI 新增 cli-check job，并在发布 job 内构建/上传 CLI 资产。

**技术栈：** Bash（`set -euo pipefail`）、curl、sha256sum、GitHub Actions（ubuntu-latest / windows-build 已存在）、uni-app `npm run build:mp-weixin`。

**设计文档：** `docs/superpowers/specs/2026-12-14-cli-self-update-design.md`

## 全局约束

- 仓库工作区 CRLF、索引 LF；Git 命令显式路径，禁止 `git add -A`。
- 每个 commit Conventional Commits 且 scope 必填；每项修复一个 commit。
- `.github/workflows/ci-cd.yml` 改动已获用户当轮授权（2026-12-14「是」「确认走 A」）；仍需在 PR 描述说明原因与影响。
- 禁止本地 `cargo build/test`、禁止起 dev server；本地只允许 `bash -n`、`prettier --check`、`eslint`、`vue-tsc -b --force` 及仓库自带门禁。
- CLI 下载必须 `curl -sSL` 跟随 GitHub 301；SHA-256 是唯一安全判据；任何失败保留旧 CLI。
- 旧仓库 `57231307/1` 已 301 到 `BingXi-ERP/bingxi-erp`，资产地址统一使用 `BingXi-ERP/bingxi-erp`。
- 新增/修改 CI job 必须同步加入 `ci-cleanup-retry` 的 `needs`（ci-cd.yml:5687）。
- 小程序包是源码构建产物（供微信开发者工具导入），不是可直接安装 apk，文案不得宣称「安装包」。（**已下线 2026-12-24**：小程序整体下线，本约束随之作废）

---

### 任务 1：CLI 抽为一等文件

**文件：**
- Create: `deploy/bingxi-cli.sh`
- Modify: `deploy/deploy.sh:588-598`（`install_cli`）及删除 heredoc `deploy/deploy.sh:595-898`
- Test: `bash -n deploy/bingxi-cli.sh deploy/deploy.sh`

**接口：**
- 消费： 当前 `deploy.sh` heredoc 中的 CLI 脚本本体（595–898 行，逐字保留）。
- 产出： `deploy/bingxi-cli.sh`（可执行 bash 脚本）；`install_cli()` 从该文件复制安装。

- [ ] **步骤 1：从 heredoc 抽取 CLI 文件（逐字保留，不在此任务改行为）**

执行：
```bash
cd /e/work/bingxi/repo1
sed -n '596,897p' deploy/deploy.sh > deploy/bingxi-cli.sh
chmod +x deploy/bingxi-cli.sh
bash -n deploy/bingxi-cli.sh
```
预期： `bash -n` 无输出且退出 0；首行 `#!/bin/bash`，末行是 `esac`。

- [ ] **步骤 2：改写 install_cli 并删除 heredoc**

把 `deploy/deploy.sh` 的 `install_cli()` 整段（588–600 行附近，含 `cat > "$cli_path" << 'CLIEOF'` 到 `CLIEOF` 结束）替换为：

```bash
install_cli() {
    log "安装 CLI 工具..."
    local cli_path="/usr/local/bin/bingxi"
    local script_dir
    script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

    rm -f "$cli_path"
    cp "$script_dir/bingxi-cli.sh" "$cli_path"
    chmod +x "$cli_path"
    log "CLI 工具安装完成: $cli_path"
}
```

删除原 heredoc 全部内容（`cat > "$cli_path" << 'CLIEOF'` 到单独一行 `CLIEOF`）。

- [ ] **步骤 3：静态检查**

执行：
```bash
cd /e/work/bingxi/repo1
bash -n deploy/deploy.sh
bash -n deploy/bingxi-cli.sh
grep -n "CLIEOF" deploy/deploy.sh || true
grep -n "bingxi-cli.sh" deploy/deploy.sh
```
预期： 两个 `bash -n` 通过；`CLIEOF` 无匹配；`install_cli` 中有一行 `cp "$script_dir/bingxi-cli.sh" "$cli_path"`。

- [ ] **步骤 4：提交**

```bash
cd /e/work/bingxi/repo1
git add deploy/deploy.sh deploy/bingxi-cli.sh
git commit -m "refactor(部署): CLI 抽为 deploy/bingxi-cli.sh 一等文件"
```

---

### 任务 2：CLI 新增 self-update 命令

**文件：**
- Modify: `deploy/bingxi-cli.sh`（新增 `SELF_UPDATE_*` 变量、`self_update()` 函数、`case` 分支 `u|self-update`）

**接口：**
- 消费： Task 1 的 `deploy/bingxi-cli.sh`；环境变量 `BINGXI_CLI_BASE_URL`（测试时覆盖 API 根地址）、`BINGXI_CLI_PATH`（测试时覆盖被替换文件路径，默认 `/usr/local/bin/bingxi`）。
- 产出： `bingxi self-update` 命令；成功退出 0 并打印版本；失败退出非零且不改 CLI 文件。

- [ ] **步骤 1：加入常量与工具函数**

在 `SERVICE_NAME="bingxi-backend"` 之后加入：

```bash
BINGXI_CLI_PATH="${BINGXI_CLI_PATH:-/usr/local/bin/bingxi}"
BINGXI_RELEASE_API="${BINGXI_CLI_BASE_URL:-https://api.github.com/repos/BingXi-ERP/bingxi-erp/releases/latest}"
BINGXI_RELEASE_BASE="${BINGXI_CLI_BASE_URL:-https://github.com/BingXi-ERP/bingxi-erp/releases/download}"
```

- [ ] **步骤 2：加入 self_update 函数**

在 `confirm_action()` 之后加入：

```bash
self_update() {
    if [ "$(id -u)" -ne 0 ] && ! sudo -n true 2>/dev/null; then
        echo "错误：self-update 需要 root 权限，请使用 root 或 sudo" >&2
        return 1
    fi

    local meta tmpdir tag version asset sha_asset latest latest_sha current_sha
    tmpdir="$(mktemp -d)"
    trap 'rm -rf "$tmpdir"' RETURN

    meta="$tmpdir/latest.json"
    if ! curl -sSL --connect-timeout 10 --max-time 30 "$BINGXI_RELEASE_API" -o "$meta"; then
        echo "错误：无法获取最新版本信息" >&2
        return 1
    fi
    tag="$(grep -o '"tag_name": *"[^"]*"' "$meta" | head -1 | cut -d'"' -f4)"
    if ! printf '%s' "$tag" | grep -qE '^v[0-9]{4}\.[0-9]+\.[0-9]+\.[0-9]{4}$'; then
        echo "错误：版本号格式异常: '$tag'" >&2
        return 1
    fi
    version="${tag#v}"
    asset="bingxi-cli-${version}.sh"
    sha_asset="${asset}.sha256"

    if ! curl -sSL --connect-timeout 10 --max-time 60 "${BINGXI_RELEASE_BASE}/${tag}/${asset}" -o "$tmpdir/$asset"; then
        echo "错误：下载 CLI 资产失败: $asset" >&2
        return 1
    fi
    if ! curl -sSL --connect-timeout 10 --max-time 30 "${BINGXI_RELEASE_BASE}/${tag}/${sha_asset}" -o "$tmpdir/$sha_asset"; then
        echo "错误：下载 CLI 校验资产失败: $sha_asset" >&2
        return 1
    fi
    if ! ( cd "$tmpdir" && sha256sum -c "$sha_asset" ); then
        echo "错误：CLI 资产 SHA-256 校验失败，保留旧版本" >&2
        return 1
    fi

    latest="$(sha256sum "$tmpdir/$asset" | awk '{print $1}')"
    current_sha="$(sha256sum "$BINGXI_CLI_PATH" 2>/dev/null | awk '{print $1}' || true)"
    if [ "$latest" = "$current_sha" ]; then
        echo "已是最新版本: $version"
        return 0
    fi

    cp "$tmpdir/$asset" "$tmpdir/bingxi.new"
    chmod +x "$tmpdir/bingxi.new"
    if ! mv -f "$tmpdir/bingxi.new" "$BINGXI_CLI_PATH"; then
        echo "错误：替换 CLI 失败，保留旧版本" >&2
        return 1
    fi
    echo "CLI 已更新到版本: $version"
}
```

- [ ] **步骤 3：加入 case 分支**

在 `case "$1" in` 中 `0|version)` 之后、`""` 之前加入：

```bash
    u|self-update)
        self_update
        ;;
```

在 `show_menu()` 的函数表中加一行 `[u] CLI 自更新`，例如放在 `[0] 查看版本` 之后；菜单选择逻辑已通过 `exec "$0" "$choice"` 支持任意 key，无需额外分支。

- [ ] **步骤 4：本地静态检查**

执行：
```bash
cd /e/work/bingxi/repo1
bash -n deploy/bingxi-cli.sh
grep -n "self-update\|sha256sum -c\|BINGXI_CLI_PATH\|BINGXI_CLI_BASE_URL" deploy/bingxi-cli.sh
```
预期： `bash -n` 通过；四组关键字均有匹配。

- [ ] **步骤 5：提交**

```bash
cd /e/work/bingxi/repo1
git add deploy/bingxi-cli.sh
git commit -m "feat(CLI): 新增 self-update 命令（SHA-256 校验+原子替换）"
```

---

### 任务 3：CI cli-check job

**文件：**
- Modify: `.github/workflows/ci-cd.yml`（新增 `cli-check` job；加入 `ci-cleanup-retry.needs`）
- Create: `scripts/ci/cli-self-update-smoke.sh`（自更新冒烟测试）
- Test: 本地 `bash -n`；CI `cli-check`

**接口：**
- 消费： `deploy/bingxi-cli.sh` 的 `BINGXI_CLI_BASE_URL` / `BINGXI_CLI_PATH`。
- 产出： CI job `cli-check`，其结论进入 `ci-cleanup-retry` 聚合门。

- [ ] **步骤 1：写冒烟测试脚本（先写测试，验证会失败）**

Create `scripts/ci/cli-self-update-smoke.sh`:

```bash
#!/usr/bin/env bash
# CLI self-update 冒烟：成功幂等 + 篡改资产校验失败保留旧文件
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$TMP/base/releases/latest" "$TMP/base/download/v2099.1.1.0000"
printf '%s\n' '{"tag_name":"v2099.1.1.0000"}' > "$TMP/base/releases/latest/index.json"
cp "$ROOT/deploy/bingxi-cli.sh" "$TMP/base/download/v2099.1.1.0000/bingxi-cli-2099.1.1.0000.sh"
( cd "$TMP/base/download/v2099.1.1.0000" && sha256sum bingxi-cli-2099.1.1.0000.sh > bingxi-cli-2099.1.1.0000.sh.sha256 )

cp "$ROOT/deploy/bingxi-cli.sh" "$TMP/cli"
chmod +x "$TMP/cli"

# 成功路径：应更新成功且第二次幂等
BINGXI_CLI_BASE_URL="file://$TMP/base/releases/latest" \
BINGXI_RELEASE_BASE="file://$TMP/base/download" \
BINGXI_CLI_PATH="$TMP/cli" \
  bash "$ROOT/deploy/bingxi-cli.sh" self-update
BEFORE="$(sha256sum "$TMP/cli" | awk '{print $1}')"
BINGXI_CLI_BASE_URL="file://$TMP/base/releases/latest" \
BINGXI_RELEASE_BASE="file://$TMP/base/download" \
BINGXI_CLI_PATH="$TMP/cli" \
  bash "$ROOT/deploy/bingxi-cli.sh" self-update
AFTER="$(sha256sum "$TMP/cli" | awk '{print $1}')"
[ "$BEFORE" = "$AFTER" ] || { echo "幂等失败" >&2; exit 1; }

# 篡改路径：校验失败，文件内容不变
printf '\n# tampered\n' >> "$TMP/base/download/v2099.1.1.0000/bingxi-cli-2099.1.1.0000.sh"
if BINGXI_CLI_BASE_URL="file://$TMP/base/releases/latest" \
  BINGXI_RELEASE_BASE="file://$TMP/base/download" \
  BINGXI_CLI_PATH="$TMP/cli" \
  bash "$ROOT/deploy/bingxi-cli.sh" self-update; then
  echo "篡改资产竟然通过" >&2; exit 1
fi
[ "$BEFORE" = "$(sha256sum "$TMP/cli" | awk '{print $1}')" ] || { echo "篡改后文件被修改" >&2; exit 1; }

echo "CLI self-update smoke OK"
```

注意：本测试依赖 CLI 的 `BINGXI_RELEASE_BASE` 环境变量（Task 2 已加入）。API 路径用 `file://.../releases/latest/index.json`；curl 对 `file://` 目录会读目录而非文件，因此 CLI 的 API 请求 URL 应在 `BINGXI_CLI_BASE_URL` 以 `file://` 开头时追加 `/index.json`。在 Task 2 的 `self_update()` 里加入：

```bash
api_url="$BINGXI_RELEASE_API"
case "$api_url" in
  file://*) api_url="${api_url%/}/index.json" ;;
esac
```
并把 `curl ... "$BINGXI_RELEASE_API"` 改为 `curl ... "$api_url"`。

- [ ] **步骤 2：运行测试确认失败（此时脚本尚未加入 CI，本地先验证行为）**

执行：
```bash
cd /e/work/bingxi/repo1
chmod +x scripts/ci/cli-self-update-smoke.sh
bash -n scripts/ci/cli-self-update-smoke.sh
bash scripts/ci/cli-self-update-smoke.sh
```
预期： 在 Task 2 完成后应输出 `CLI self-update smoke OK`；若失败，按错误修正 Task 2 实现。

- [ ] **步骤 3：新增 cli-check job**

在 `.github/workflows/ci-cd.yml` 中 `ci-static-checks` job 之后插入：

```yaml
  cli-check:
    name: 🛠️ CLI 检查
    runs-on: ubuntu-latest
    timeout-minutes: 60
    needs: [ci-info]
    if: needs.ci-info.outputs.full_suite == 'true'
    steps:
      - name: 检出代码
        uses: actions/checkout@fbc6f3992d24b796d5a048ff273f7fcc4a7b6c09 # v5
        with:
          fetch-depth: 0
      - name: Bash 语法检查
        run: |
          set -euo pipefail
          bash -n deploy/bingxi-cli.sh
          bash -n deploy/deploy.sh
          bash -n scripts/ci/cli-self-update-smoke.sh
      - name: CLI 静态断言
        run: |
          set -euo pipefail
          grep -q "self-update" deploy/bingxi-cli.sh
          grep -q "sha256sum -c" deploy/bingxi-cli.sh
          ! grep -q "57231307/1" deploy/bingxi-cli.sh
          grep -q "bingxi-cli.sh" deploy/deploy.sh
          ! grep -q "CLIEOF" deploy/deploy.sh
      - name: self-update 冒烟
        run: bash scripts/ci/cli-self-update-smoke.sh
```

- [ ] **步骤 4：加入 ci-cleanup-retry 的 needs**

在 `.github/workflows/ci-cd.yml:5691` 的 needs 列表里，于 `ci-static-checks` 之后加入 `cli-check,`。

- [ ] **步骤 5：提交**

```bash
cd /e/work/bingxi/repo1
git add .github/workflows/ci-cd.yml scripts/ci/cli-self-update-smoke.sh
git commit -m "ci(cli): 新增 CLI 语法/静态/自更新冒烟检查门"
```

---

### 任务 4：发布 CLI 独立资产

**文件：**
- Modify: `.github/workflows/ci-cd.yml`（`package-release` 产物步骤、`github-release` 上传步骤）
- Test: CI `package-release` / `github-release`

**接口：**
- 消费： Task 1 的 `deploy/bingxi-cli.sh`；`package-release.outputs.version`。
- 产出： Release 资产 `bingxi-cli-<ver>.sh` 与 `.sha256`。

- [ ] **步骤 1：package-release 生成 CLI 资产**

在 `package-release` 的「创建 TAR.GZ 发布包」步骤之前加入：

```yaml
      - name: 准备 CLI 独立发布资产
        run: |
          set -euo pipefail
          VERSION="${{ needs.ci-build-rust.outputs.version }}"
          cp deploy/bingxi-cli.sh "bingxi-cli-${VERSION}.sh"
          sha256sum "bingxi-cli-${VERSION}.sh" > "bingxi-cli-${VERSION}.sh.sha256"
          ls -lh "bingxi-cli-${VERSION}.sh" "bingxi-cli-${VERSION}.sh.sha256"
```

在同 job 的 `actions/upload-artifact` 上传步骤的 `path:` 列表中加入这两个文件（与 `release-*.tar.gz` 同 artifact）。

- [ ] **步骤 2：github-release 上传 CLI 资产**

在 `github-release` job 的 `gh release upload`/`gh release create` 资产参数中加入：

```bash
CLI_FILE="bingxi-cli-${VERSION}.sh"
CLI_SHA="${CLI_FILE}.sha256"
```

上传清单从 `"$RELEASE_FILE" "$SHA_FILE" "$MD_FILE"` 改为 `"$RELEASE_FILE" "$SHA_FILE" "$MD_FILE" "$CLI_FILE" "$CLI_SHA"`（两处：已有 Release 的 `--clobber` 路径与新建 Release 路径都要加）。

- [ ] **步骤 3：提交**

```bash
cd /e/work/bingxi/repo1
git add .github/workflows/ci-cd.yml
git commit -m "ci(release): 发布 CLI 独立脚本与 SHA-256 校验资产"
```

---

### 任务 5：发布小程序源码包（**已下线 2026-12-24，任务作废**：小程序整体下线，项目只保留手机端与 Web 端，发布链不再产出小程序资产；本任务内容保留为历史记录）

**文件：**
- Modify: `.github/workflows/ci-cd.yml`（`github-release` job 内新增构建+打包+上传步骤）
- Test: CI `github-release`

**接口：**
- 消费： `miniapp/` 源码；`package-release.outputs.version`；Node.js（workflow 已配置）。
- 产出： Release 资产 `miniapp-mp-weixin-<ver>.tar.gz` 与 `.sha256`。

- [ ] **步骤 1：github-release 内构建并打包小程序**

在 `github-release` job 的「生成官方校验资产」步骤之后、「创建 Release」步骤之前插入：

```yaml
      - name: 构建并打包小程序源码产物
        run: |
          set -euo pipefail
          VERSION="${{ needs.package-release.outputs.version }}"
          npm --prefix miniapp ci
          npm --prefix miniapp run build:mp-weixin
          node scripts/ci/miniapp-check-size.mjs miniapp/dist/build/mp-weixin 2048
          tar -czf "miniapp-mp-weixin-${VERSION}.tar.gz" -C miniapp/dist/build mp-weixin
          sha256sum "miniapp-mp-weixin-${VERSION}.tar.gz" > "miniapp-mp-weixin-${VERSION}.tar.gz.sha256"
          ls -lh "miniapp-mp-weixin-${VERSION}.tar.gz" "miniapp-mp-weixin-${VERSION}.tar.gz.sha256"
```

- [ ] **步骤 2：上传小程序资产到 Release**

在 Task 4 的两处 `gh release upload/create` 资产清单里继续加入：

```bash
MINIAPP_FILE="miniapp-mp-weixin-${VERSION}.tar.gz"
MINIAPP_SHA="${MINIAPP_FILE}.sha256"
```
并将资产参数扩展为 `"$RELEASE_FILE" "$SHA_FILE" "$MD_FILE" "$CLI_FILE" "$CLI_SHA" "$MINIAPP_FILE" "$MINIAPP_SHA"`（两处都改）。

- [ ] **步骤 3：提交**

```bash
cd /e/work/bingxi/repo1
git add .github/workflows/ci-cd.yml
git commit -m "ci(release): 发布小程序源码构建包与校验资产"
```

---

### 任务 6：文档与端到端验收

**文件：**
- Modify: `deploy/README.md`（若存在则更新，否则新建 `deploy/README.md`）
- Test: 手动检查 Release 资产清单

**接口：**
- 消费： Task 2–5 产物。
- 产出： 运维文档，说明 `bingxi self-update` 用法与配套资产含义。

- [ ] **步骤 1：写运维说明**

Create/Modify `deploy/README.md`，内容包含：

```markdown
# 部署与 CLI 运维

## CLI 自更新

在服务器执行：

```bash
sudo bingxi self-update
```

该命令从 GitHub Release 下载 `bingxi-cli-<ver>.sh` 与 `.sha256`，校验通过后原子替换 `/usr/local/bin/bingxi`；校验失败或网络失败均保留旧 CLI。已是最新版本时提示「已是最新版本」。

## Release 配套资产

- `release-<ver>.tar.gz`：应用发布包（后端+前端+deploy 脚本）
- `bingxi-cli-<ver>.sh` + `.sha256`：管理 CLI 独立资产
- ~~`miniapp-mp-weixin-<ver>.tar.gz` + `.sha256`：小程序源码构建产物（供微信开发者工具导入）~~（已下线 2026-12-24，随之作废）
```

- [ ] **步骤 2：端到端验收（合并后手动发版轮）**

Run（在 CI 发版 run 的 artifact/Release 页面）：
```bash
gh release view v<ver> --json assets -q '.assets[].name'
```
预期： 输出同时包含 `release-<ver>.tar.gz`、`bingxi-cli-<ver>.sh`、`bingxi-cli-<ver>.sh.sha256` 及各自校验资产（小程序资产 `miniapp-mp-weixin-<ver>.tar.gz` 已随 2026-12-24 小程序下线不再产出）。

- [ ] **步骤 3：提交**

```bash
cd /e/work/bingxi/repo1
git add deploy/README.md
git commit -m "docs(deploy): 说明 CLI 自更新与 Release 配套资产"
```
