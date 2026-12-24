# 系统模型证据索引

配套 `system-model.structurizr.dsl` 与 `capability-map.dot`。DSL 内每个节点已带 `sourceRefs`，本文件补三件事：取证台账、置信度判定依据、待验证清单。

取证时间 2026-11-26，主仓 `E:\work\bingxi\repo1`（已排除 `.qoder/worktrees/` 下的工作树副本）。
取证手段：文件枚举 + 行数统计 + 定向 grep + 关键装配点逐行读；未执行任何本地编译/测试。

> **📌 小程序下线标记（2026-12-24）**：小程序已下线（用户裁定：项目只保留手机端与 Web 端）。本索引中以小程序为取证对象的条目保留为**下线前历史事实**，在 DSL 与图中已标 `Offline` 标签，不再代表当前交付面。

## 置信度判定口径

| 标签 | 判定条件 | 本模型实例 |
| --- | --- | --- |
| high | 装配点、清单、路由注册、依赖声明等直接代码证据 | 洋葱栈定序、路由 nest 清单、SeaORM 实体、nginx 反代 |
| medium | 多路间接信号一致但无直接确认 | 客户门户边界、Kafka 收发、AI 出网 |
| low | 仅由命名/目录/文档推知 | 小程序使用者角色、duibu.cn 用途（小程序域已于 2026-12-24 下线，两项随之关闭） |
| unknown | 刻意留空待查 | 支付回调链路 |

## 规模实测台账

| 对象 | 实测 | 与既有文档差异 |
| --- | --- | --- |
| backend `.rs` 源文件 | 1160（约 31.6 万行） | — |
| `models/` 实体 | 365 个 `.rs`（顶层 338 + `dto/` + `status/`） | 文档写 326 |
| `models/status/` | 14 个词表文件（`mod.rs:16-40` facade） | — |
| `handlers/` | 179 个顶层 `*_handler.rs` + `advanced/`(7) + `color_card/`(8) | 文档写 180 |
| `services/` | 222 个顶层 `.rs` + 37 个 `*_ops/` 子目录 | 文档写 410 |
| `routes/` | 44 个文件 | 文档写 43 |
| `middleware/` | 22 个文件 | 文档写 20 |
| 迁移 | `backend/migration/src/` 200 个 `.rs`，其中 `m0*.rs` 134 个、域 `mod.rs` 62 个，最大编号 **m0141** | 文档写 `backend/migrations/` |
| `frontend/src/views/` | 114 项 | 文档写 81 |
| `frontend/src/api/` | 约 120 个 `.ts` | 文档写 96 |
| 测试 | frontend 单测 62 / e2e spec 470 / backend 测试 545 | — |
| CI job | `ci-cd.yml` 28 个 job，全部 `ubuntu-latest`，超时 360 分钟 | — |

## 结构证据（节点）

- 双模式装配：`backend/src/main.rs:84-103`（完整 `:91-94` / Setup `:100-101`）
- Setup 三接口与 exit 切换：`bootstrap/routes_bootstrap.rs:184-194`、`:126-135`、标志位 `:42-72`
- 连接与 RLS 钩子：`bootstrap/infra_bootstrap.rs:84-116`（钩子 `:113`）、`backend/src/database/mod.rs:6-19,35-41`
- 洋葱栈唯一定序点：`bootstrap/middleware_bootstrap.rs:84-148`，顺序注释 `:75-78`，auth 实为最外层先执行 `:240-274`，RLS 曾错位的缺陷记录 `:106-107`
- 路由挂载全貌：`routes/mod.rs:create_router :510-597`、根域 merge `build_erp_root_router :447-472`、基础设施路由 `:493-506`、链尾 sql_injection `:594`
- 权限键推导：`middleware/permission.rs:86,125-127,212-223,318-364` + `utils/path_utils.rs:101-119,144,250`
- 信封与旁路：`utils/response.rs:17-26,40-45,71-80,88-115,133-138`；旁路 `utils/error.rs`（1260 行/11 处 IntoResponse）、`handlers/budget_management_handler.rs:924,938,954,972,1005`、`handlers/supplier_handler.rs:1232`、`routes_bootstrap.rs:50-72`
- AppState 与循环依赖动机：`container/mod.rs:10-45,125,453`、`lib.rs:8-9`
- WS / 检索 / 调度 / 可观测 / CLI：`websocket/notifications.rs`(697)、`search/elastic.rs:185,213,245`、`utils/scheduler_framework.rs:146,263-289` + `service_bootstrap.rs:870-976`、`observability/{config,span,trace_context}.rs` + `telemetry.rs:1-38`、`cli/mod.rs:20-35` + `bin/cli.rs:9-13`
- 客户端：`frontend/src/api/request.ts:125,129,192,236-268`、`miniprogram/libs/utils/apiGateway.js:32`（小程序已下线 2026-12-24）、`mobile-app/src-tauri/tauri.conf.json:9-10`
- 入口层：`deploy/nginx.conf:39,56-66,58,83-86`、`frontend/nginx.conf:3,19,37`、`deploy/bingxi-backend.service:9-37`、`快速部署/install.sh:1-20,73`
- 容器缺失事实：全仓 find 仅命中 `compose.scan-baseline.yml`，**无任何 Dockerfile / 可编排 compose**（该文件 `:9` 自陈此事）

## 关系证据（边）

| 边 | 类型 | 证据 |
| --- | --- | --- |
| SPA → 后端 | 运行时调用，同步 HTTP | `api/request.ts:125` baseURL + `:129` withCredentials |
| 小程序 → 后端（已下线 2026-12-24） | 运行时调用，同步 HTTP | `apiGateway.js:32`、`app.js:48`；CI 端点对账 `miniprogram-checks.yml:9` |
| 安卓壳 → SPA | 装载（非调用） | `tauri.conf.json:9-10` frontendDist/devUrl、`lib.rs:61` 复用 httpOnly+CSRF |
| 后端 → PG | 数据访问 | `infra_bootstrap.rs:84-116`、`Cargo.toml:24` |
| 后端 → Redis | 缓存/发布订阅，可降级 | `redis_cache.rs:40-54`（未配置即 no-op）、`service_bootstrap.rs:144-154` |
| 后端 → ES | 运行时调用，HTTP | `search/elastic.rs:185-245`、启动建索引 `service_bootstrap.rs:142` |
| 后端 → Kafka | 事件发布（未证实） | `Cargo.toml:139`、`settings.rs:1164-1182`、`config.yaml.example:76` |
| 后端 → 本地磁盘 | 读写 | `routes/static.rs`、`routes/mod.rs:493-506`；无对象存储依赖 |
| 后端 → 邮件/微信/AI | 出站集成 | `email_service.rs:222`、`services/mod.rs:240,409-410`、`handlers/advanced/` |
| nginx → 后端 | 反向代理 + WS Upgrade | `deploy/nginx.conf:58,56-66` |
| 权限键 ← URL 段 | 配置耦合（非调用） | `permission.rs:212-223,318-364` |

## 状态词表证据（写入方为唯一事实来源）

| 单据 | 状态值（原样大小写） | 证据 |
| --- | --- | --- |
| sales_order | draft/pending/approved/partial_shipped/shipped/completed/cancelled/rejected（小写；`CREATE_INITIAL=draft`，`EDIT_OUT_EDGES=[]`） | `status/sales.rs:14-65` |
| sales_return | DRAFT/SUBMITTED/APPROVED/REJECTED/COMPLETED（**大写**） | `status/sales.rs:85-110` |
| custom_order | 11 态 draft→…→after_sales/change_pending/completed/cancelled | `status/sales.rs:114-190` |
| purchase_order | DRAFT/PENDING_APPROVAL/SUBMITTED/APPROVED/REJECTED/CLOSED/CANCELLED/COMPLETED/PARTIAL_RECEIVED | `status/purchase_inventory.rs:13-31` |
| inventory_count | pending/in_review/completed（**无 in_progress**） | `status/purchase_inventory.rs:58-363` |
| flow_card | 小写九态 **+ 大写镜像态**（双轨并存） | `status/production.rs:71-102` |
| dye_batch | 16 态 DB 规则表驱动 | `status/quality_dyeing.rs:11-221`、`services/dye_batch_state_machine_service.rs:1-14` |
| voucher / accounting_period | draft/submitted/reviewed/posted；OPEN/CLOSED | `status/finance.rs:11-277` |
| 中文词表 | 坯布/成品布/辅料；优等品/一等品/合格品；合格/待检/不合格；一等品/二等品/等外品 | `status/general.rs:51-127`、`purchase_inventory.rs` |

## 待验证清单（按优先级）

1. **Kafka 运行期是否挂载** — 读 `bootstrap/service_bootstrap.rs` 全量装配段与 `services/event_kafka.rs` 调用方。判定它是真实事件总线还是死代码。
2. **RLS fail-open 的实际覆盖面** — 策略在 GUC 未设时放行（`middleware/rls_context.rs:13-16,21`），只有 13 个实体带 `department_id`。需要枚举哪些表有策略、哪些只靠应用层 `apply_data_scope` 兜底。
3. **支付回调是否存在** — 已知 `/webhooks` 属 analytics 域；渠道配置面存在但无凭证预置。此项在产品授权前不得写入任何"已验证链路"。
4. **财务根域的真实前缀面** — `finance::sub_routes()`（`routes/mod.rs:569`）与 `routes/finance.rs`(1224 行) 的子前缀清单未逐一展开；`capability-map.dot` 中相关灰节点即此项。
5. **客户门户的权限裁剪落地** — 外壳面/业务面分层需回读实现而非裁定文档。
6. **`duibu.cn` 的角色** — 若涉及真实数据出口，需并入 `data-cross-border-compliance.md` 的出境流清单（该文档现列 SMTP/Kafka/数据库备份三类）。
7. **端口口径冲突** — 后端默认 8082（`config.yaml.example:14-16`、`frontend/nginx.conf:37`），但 `monitoring/prometheus.yml:32-37` 抓 `localhost:8080/metrics`。见 `architecture-review.md`。
