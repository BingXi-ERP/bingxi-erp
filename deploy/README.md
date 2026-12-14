# 部署与 CLI 运维

## 部署脚本

- `deploy.sh`：服务器部署主脚本（全新部署 / 更新部署），含备份、停服、二进制/前端替换、数据库迁移、健康检查与回滚。
- `deploy-latest.sh`：从 GitHub Release 拉取最新版发布包的脚本。
- `bingxi-cli.sh`：系统管理 CLI 的源文件。`deploy.sh` 的 `install_cli()` 会把它安装为 `/usr/local/bin/bingxi`。

## CLI 自更新

在服务器执行：

```bash
sudo bingxi self-update
```

该命令从 GitHub Release 下载 `bingxi-cli-<ver>.sh` 与 `.sha256`，校验通过后原子替换 `/usr/local/bin/bingxi`：

- 校验失败或网络失败均保留旧 CLI，退出非零；
- 已是最新版本时提示「已是最新版本」，不做替换；
- 可用 `BINGXI_CLI_BASE_URL` 与 `BINGXI_RELEASE_BASE` 覆盖下载地址（CI 冒烟测试用；生产不需要设置）。

交互菜单中按 `u` 也可触发自更新。

## Release 配套资产

| 资产 | 含义 |
|---|---|
| `release-<ver>.tar.gz` | 应用发布包（后端 + 前端 + deploy 脚本） |
| `bingxi-cli-<ver>.sh` + `.sha256` | 管理 CLI 独立资产，供 `bingxi self-update` 使用 |
| `miniapp-mp-weixin-<ver>.tar.gz` + `.sha256` | 小程序源码构建产物（供微信开发者工具导入，非可直接安装 apk） |

## CLI 更新与系统更新的区别

- `bingxi self-update`：只更新管理 CLI 自身，不动后端/前端/数据库。
- `bingxi update`：更新应用（后端/前端），不会刷新 CLI 自身。CLI 落后时用 `self-update` 单独升级。
