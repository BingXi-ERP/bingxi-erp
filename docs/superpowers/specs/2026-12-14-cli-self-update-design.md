---
name: CLI 自更新与独立发布设计
description: bingxi CLI 抽为一等文件、self-update 命令、CI 检查与独立发布 CLI/脚本资产的分层设计
metadata:
  type: design
  date: 2026-12-14
  status: approved-design
---

# CLI 自更新与独立发布设计

## 背景与问题

服务器上的 `/usr/local/bin/bingxi` 是部署时由 `deploy.sh` 的 `install_cli()` 通过 `cat > ... << 'CLIEOF'` heredoc 生成的静态副本。由此产生三个问题：

1. **CLI 无法更新自身**：`bingxi update` 只更新应用，不刷新 CLI 副本。源码修好后服务器上的旧 CLI 仍带旧缺陷（硬编码已 301 的旧仓库名、版本探测 `curl -s` 不跟随重定向导致「无法获取最新版本信息」）。
2. **CLI 不是一等文件**：嵌在 40KB 的 `deploy.sh` 中（595–898 行），无法单独测试、单独发布、单独做版本校验。
3. **CI 没有 CLI 检查/发布能力**：发布产物只有 `release-<ver>.tar.gz`（约 48MB）+ 校验资产，服务器仅为了换一个小脚本就得下载整包（该服务器回源 GitHub 约 5–8KB/s，需 30–40 分钟）。

## 目标与非目标

**目标**：
- 一句 `bingxi self-update` 在服务器完成 CLI 自身升级，带 SHA-256 强校验、失败保留旧 CLI。
- CLI 有独立源文件，可单独 `bash -n` 与冒烟测试。
- CI 对 CLI 做静态/行为检查，并在 Release 中单独发布 CLI 脚本 + 校验资产。

**非目标**：
- 不改 `bingxi update` 的应用更新流程（避免在执行中的脚本替换自身）。
- 不引入新语言/运行时（CLI 继续是 bash）。
- 不把 CLI 版本号与应用版本号强行解耦（发布资产名带应用版本号即可）。

## 架构

### 1. 一等问题：CLI 抽为一等文件

新增 `deploy/bingxi-cli.sh`，内容为现 `deploy.sh` heredoc（595–898 行）的脚本本体，逐字保留、不改行为。`deploy.sh` 的 `install_cli()` 改为：

```bash
install_cli() {
    log "安装 CLI 工具..."
    local cli_path="/usr/local/bin/bingxi"
    rm -f "$cli_path"
    cp "$SCRIPT_DIR/bingxi-cli.sh" "$cli_path"
    chmod +x "$cli_path"
    log "CLI 工具安装完成: $cli_path"
}
```

`SCRIPT_DIR` 取 `deploy.sh` 所在目录，避免 cwd 依赖。heredoc 整体删除，`deploy.sh` 体积从约 40KB 降到约 12KB。

### 2. CLI 新增 `self-update` 命令

在 `deploy/bingxi-cli.sh` 的命令分支中新增 `self-update`（编号选 `u`，不与 0–9/q 冲突）：

流程：
1. `require_root`（写 `/usr/local/bin` 需 root 或 sudo）；
2. `curl -sSL --connect-timeout 10 --max-time 30` 请求 `${RELEASE_API}`（`https://api.github.com/repos/BingXi-ERP/bingxi-erp/releases/latest`），解析 `tag_name`；
3. `ASSET_NAME="bingxi-cli-${TAG_NAME#v}.sh"`，下载 `https://github.com/BingXi-ERP/bingxi-erp/releases/download/${TAG_NAME}/${ASSET_NAME}` 与其 `.sha256`；
4. 用 `sha256sum -c` 校验下载文件，失败即 `exit 1`，不替换；
5. 若下载文件的 sha256 与当前 `/usr/local/bin/bingxi` 相同，输出「已是最新版本」并结束（幂等）；
6. 写临时文件 → `chmod +x` → `mv -f` 原子替换 → 解析并打印新脚本版本。

安全边界：
- 下载地址固定为 `api.github.com/repos/BingXi-ERP/bingxi-erp/releases/latest` 返回的 `tag_name` 拼接，不接受命令行传入 URL（避免 SSRF/任意下载）。
- `BINGXI_CLI_BASE_URL` 环境变量仅用于 CI 冒烟测试；生产未设置时走固定 Release 地址。
- SHA-256 为唯一安全判据；校验失败、下载失败、解析失败一律保留旧 CLI 并退出非零。
- `curl` 全部带 `-sSL`（跟随 GitHub 301，不用 `-k`）。

### 3. CI 检查 job `cli-check`

新增 job（名 `🛠️ CLI 检查`）：
- `needs: [ci-info]`，`if` 与其余测试面一致（PR 与手动全量轮跑）；
- `bash -n deploy/bingxi-cli.sh` 与 `bash -n deploy/deploy.sh`；
- 静态断言：CLI 含 `self-update` 分支、含 `sha256sum -c`、无任何已 301 的旧 GitHub 仓库路径（grep `57231307/`、`github.com/.*/1/`）；`deploy.sh` 的 `install_cli` 引用 `bingxi-cli.sh` 且不再含 `<< 'CLIEOF'`；
- 行为冒烟：`BINGXI_CLI_BASE_URL` 指向本地 `file://` 目录（CLI 内用 `curl -sSL` 支持 file 协议），预置一份合法 asset + `.sha256` 与一份被篡改的 asset，跑 `self-update` 验证「校验成功且幂等」「篡改资产校验失败不改文件」两条路径。
- 加入 `ci-cleanup-retry` 的 `needs` 列表（必检项，2026-10-24 实证 needs 列全 job）。

### 4. CI 发布资产

- `package-release`：把 `deploy/bingxi-cli.sh` 复制为 `bingxi-cli-<ver>.sh`，生成 `bingxi-cli-<ver>.sh.sha256`（与现有 `release-*.tar.gz.sha256` 同规格）；加入上传 artifact。
- `github-release`：`gh release` 上传/更新这两个新资产（`--clobber`，与现有发布包同 Release 同 tag）。
- 产物命名：`bingxi-cli-<应用版本号>.sh` 与 `.sha256`，例：`bingxi-cli-2026.12.13.1112.sh`。

### 5. 数据流

```
仓库 deploy/bingxi-cli.sh
   ├─ CI cli-check：bash -n + 静态断言 + 冒烟
   └─ CI package-release → bingxi-cli-<ver>.sh(.sha256) → github-release asset
服务器 bingxi self-update
   → GET releases/latest → tag → 下载 asset + sha256 → 校验 → 幂等判断 → 原子替换 /usr/local/bin/bingxi
```

### 6. 错误处理

| 失败点 | 行为 |
|---|---|
| 无 root/sudo | 提示并退出，不改文件 |
| API/下载失败 | 打印错误并退出非零，不改文件 |
| SHA-256 不匹配 | 打印「校验失败」并退出非零，不改文件 |
| 已是最新 | 打印「已是最新版本」，退出 0 |
| 替换失败（mv 失败） | 保留旧 CLI，退出非零 |

### 7. 测试策略

- 本地：`bash -n` 两脚本；`prettier/eslint/vue-tsc` 不涉及（纯 shell）。
- CI `cli-check`：静态断言 + 两条冒烟路径（成功幂等 / 校验失败保留）。
- 发布验证：`github-release` 上传后校验资产存在（复用现有 fail-fast 判据）。

### 8. 回滚

- CLI 脚本：`bingxi self-update` 失败保留旧副本；如需强制回退，从对应 tag 的 `bingxi-cli-<ver>.sh` 重新下载替换。
- CI job：revert 引入 `cli-check` 与发布资产的 commit 即恢复原发布内容。
- 一等文件抽取：revert `install_cli` 改动并把 `bingxi-cli.sh` 内容粘回 heredoc（本设计的 commit 保留原脚本内容，revert 可逆）。

### 9. 小程序源码包发布（**已下线 2026-12-24，不再实施**）

**下线裁定**：小程序已整体下线（用户裁定：项目只保留手机端与 Web 端），本节连同第 10 节验收标准第 6/7 条一并作废，发布链不再产出小程序资产。下文保留为设计时点的历史记录。

**问题**：`miniapp-windows-build.yml` 已在 Windows runner 上真实 `npm run build:mp-weixin` 并校验包体积，但产物 `miniapp/dist/build/mp-weixin` 只校验不上传，主发布链 `package-release → github-release` 的 needs 与资产列表里完全没有小程序。结果是「源码上线但发布包从未产出」。

**方案（选 A：发布 job 内直接构建）**：在 `github-release` job（或紧邻的新 job）里，`actions/checkout` 后加一步：
- `npm --prefix miniapp ci` → `npm --prefix miniapp run build:mp-weixin`；
- 把 `miniapp/dist/build/mp-weixin` 打成 `miniapp-mp-weixin-<ver>.tar.gz`，生成 `.sha256`；
- 与 `release-*.tar.gz`、CLI 资产一起 `gh release upload ... --clobber` 到同一 Release。

不改独立 workflow 的触发面（避免跨 workflow `needs` 的脆弱编排）；发布轮统一在 `ci-cd.yml` 内产出所有配套资产。

**边界**：小程序包是源码构建产物（供微信开发者工具导入/上传），不是可直接安装的 apk；不宣称是「安装包」。体积门禁沿用 `miniapp-check-size.mjs`。

### 10. 验收标准（补充）

6. ~~最新 Release 含 `miniapp-mp-weixin-<ver>.tar.gz` 与 `.sha256` 两个资产~~（**已下线 2026-12-24，小程序域整体下线，该条作废**）；
7. ~~发布 job 的小程序构建步骤失败即阻塞 Release~~（**已下线 2026-12-24，随之作废**）。

## 验收标准

1. 服务器执行 `bingxi self-update` 能升级自身，且失败场景不改文件；
2. CI `cli-check` job 全绿，包含 bash -n、静态断言与冒烟测试；
3. 最新 Release 含 `bingxi-cli-<ver>.sh` 与 `.sha256` 两个资产；
4. `deploy.sh` 的 `install_cli` 从一等文件安装，heredoc 已删除；
5. 所有改动有独立 commit / PR，CI 全绿后合并；
6. ~~最新 Release 含 `miniapp-mp-weixin-<ver>.tar.gz` 与 `.sha256` 两个资产~~（**已下线 2026-12-24，小程序域整体下线，该条作废**）；
7. ~~发布 job 的小程序构建步骤失败即阻塞 Release（fail-visible，不静默跳过）~~（**已下线 2026-12-24，随之作废**）。
