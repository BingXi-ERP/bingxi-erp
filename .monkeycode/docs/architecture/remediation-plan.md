# 整改计划（按优先级与可并行性排序）

配套 `architecture-review.md`、`risk-map.dot`、`violations.csv`。2026-11-26。
原则：**先补"错了会报错"的机制，再做结构拆分**。本仓库最大的一类风险是 silent-wrong，不是崩溃。
每项都给了验收判据；标 🔒 的项触碰 `.github/workflows/ci-cd.yml` 或门禁判定，**必须先取得当轮明确授权**。

## 第 0 波　零风险度量与登记（1 天，可全部并行）

| 项 | 动作 | 验收 |
| --- | --- | --- |
| A1 | 把本轮三张 JSON/CSV（`dependency-graph.json`、`contract-path-dependency.json`、`violations.csv`）与 DOT 纳入 `.monkeycode/docs/architecture/` 索引，作为后续 diff 基线 | 复跑 `F:/tmp/depgraph.cjs` 与 `contractpaths.cjs` 输出与在档 JSON 一致 |
| A2 | 用 `git ls-files .monkeycode` 确认该目录不入库，避免误提交 | porcelain 干净 |
| A3 | 把 `ARCHITECTURE.md` 顶部加一行"技术栈/ER 已过时，以 `architecture/system-model.*` 为准"的指引 | 不删旧文，只加指引（可回退） |
| A4 | 修 `monitoring/prometheus.yml` 端口与后端默认端口对齐（8082），或反过来显式声明部署端口 | 改后 `bingxi-backend` job 有非空 target（需运行环境确认，本地不可验） |

## 第 1 波　补 silent-wrong 的机制（最高性价比，1–2 周）

**B1　状态词表同义异写收口**（对应 F2）
- 先做普查：对 14 个词表文件，grep 每个常量的**写入点**与**比较点**，列出大小写双轨清单（已知：`flow_card` 镜像态、`purchase_order` 的 `PENDING_APPROVAL`/`SUBMITTED`、`inventory_count` 无 `in_progress`）。
- 再定口径：每个单据只保留一个写入方词表，废弃侧改为常量别名或直接删除（不保留兼容 shim）。
- 验收：新增一条 CI 静态锁——禁止在 services/handlers 里出现字面量状态字符串比较，只允许引用 `models::status::*`；参照 `utils/sales-status.ts:74` 的抛错范式给其余 12 个域补 `normalize*`。
- 风险：静态锁本身要防假绿，须带变异夹具自证（本项目既有经验：判定器要先证明有检测力）。

**B2　迁移注册完整性门**（对应 F6）
- 动作：加一个只读校验（脚本级，不改 ci-cd.yml 判定逻辑之前先本地/旁路跑）——`backend/migration/src/domain/**/m0*.rs` 文件名集合 ⊆ `migration/src/lib.rs` 注册集合，缺口即列名退出非零。
- 同步核对编号连续性（当前最大 m0141，历史上有 546 号被占的教训）。
- 验收：故意建一个未注册迁移文件，门必须红；删掉后恢复绿。
- 🔒 若要把该门挂进 `ci-cd.yml` 并登记进 `ci-cleanup-retry` 的 `needs`（现 27 个 job），需当轮授权。

**B3　前缀写法统一**（对应 F4 的写法部分）
- 动作：把小程序 179 处硬编码 `/api/v1/erp/...` 收敛到 `BINGXI_PREFIX`（`libs/utils/apiGateway.js:32`）；SPA 剩余 11 处（`router/index.ts`、`store/system.ts`、`utils/{monitor,performance,websocket}.ts`、`views/Setup.vue`）逐个判定是"必须绕过 baseURL"还是"该改相对写法"。
- 验收：新增静态门统计"硬编码全前缀计数"并配棘轮基线（只降不升）；不改 `mp-endpoint-check.cjs` 的既有对账语义。

**B4　信封旁路清点**（对应 F3）
- 动作：把四类旁路分类归档——设计内（二进制导出 `supplier_handler.rs:1232`、Setup 模式 `routes_bootstrap.rs:50-72`）保留并写明豁免理由；真旁路（`budget_management_handler.rs:924,938,954,972,1005` 的裸 `Json(json!)`）改走 `ApiResponse`。
- 前端连带：先清 `views/account-subject/tabs/SubjectListTab.vue:312` 这类 `d?.items || d?.data || d?.list || []` 三键试探（它掩盖的是契约不确定），改成按实体字段名直取。
- 验收：`check-api-envelope.mjs` 扩面到覆盖 `Json(json!` 直返；`frontend/src/api/` 维持 0 兜底不回退。

## 第 2 波　数据范围与入口安全（需产品/运维口径，2–4 周）

**C1　RLS 覆盖面定案**（对应 F1）
- 先量：枚举现有 `CREATE POLICY` 的表集合，与 13 个带 `department_id` 的实体、以及 8 个 Scheduler 的查询路径对齐，产出一张"哪些表 DB 强制 / 哪些只靠应用层"的清单。
- 再定：把策略从 fail-open 改为 fail-closed（GUC 未设 ⇒ 拒绝而非放行），或明确"RLS 只覆盖这 13 张表，其余由 service 层负责"并把该边界写进 `CODEBASE_INTERNALS.md`。
- ⚠ 顺序不可颠倒：先改 fail-closed 会让所有无上下文路径（后台任务、CLI、初始化）读不到数据。**必须先做 Scheduler 的上下文注入设计**。
- 验收：一条集成用例断言"无 GUC 时按既定口径的行为"，且既有 e2e 全绿。

**C2　入口 TLS 与部署形态**（对应 F7）
- 动作：把 SSL include 片段做成仓库内模板 + `check-deploy.sh` 检查项（未启用 443 则部署告警），而不是只在 `nginx.conf:83-86` 注释里写步骤。
- 决策项（交用户裁定，不擅自推进）：是否引入容器化。现状是单 Linux + systemd + 无 Dockerfile（`compose.scan-baseline.yml:9` 自陈），引入属重大架构变更，且与"不再追部署事项"的既有工作约定冲突——**本计划不改部署形态，只补可检查性**。

**C3　可选依赖降级可见化**（对应 F8）
- 动作：`redis_cache.rs:40-54` 的 no-op 降级要产生**显式启动告警日志**（本项目规则：每步都要有显式日志，成功失败都打），并在 `/health/readiness` 暴露"Redis 未接入"状态；多实例部署时该状态应为阻断级。
- Kafka：确认装配与否。若无 producer，按 `dead-code-audit` 口径处理（不保留"以后可能要用"的抽象）。

## 第 3 波　结构演进（长线，按域切片，不设 deadline）

**D1　断环最小集**（对应 F5）：先 `services→container`(22) 与 `services↔middleware`(12/7)，再 `utils→middleware`(4)、`services→handlers`(3)、`constants→utils`(1)。
断环方向沿用已有 `cache_backend.rs:30-45` 的 trait + Mock 范式（该抽象已存在，属补齐而非新造）。每断一条即跑全量 CI 取红。
**不要求一次做完**：层级环不产生线上事故，收益是可测试性与编译面波及，排序低于第 1/2 波。

**D2　巨型文件按域拆**（对应 F9）：`crm_handler.rs` 2262 → 参照 `PurchaseOrderDto` 的 `services/po/` 拆分范式分 CRUD/查询/富化；`event_bus_ops/listener.rs` 1958 → 按事件族分。
约束：拆分不改行为、不改路由快照（`route-snapshot.mjs --check` 须逐字节不变）。

**D3　allow 抑制清偿**（对应 F10）：879 处 `#[allow` 中 `allow(dead_code)` 是主体。以 `dead-code-audit.yml`（周一 cron）的产出为清单逐批删，**不新增** allow。

**D4　软删口径统一**（对应 F13）：先定"哪些单据软删、哪些作废"，再决定 `sales_orders` 是否补 `is_deleted`（补列要同步扫 545 个测试构造点，历史出过 E0063）。

**D5　版本同源**（对应 F17）：7 处版本声明收敛到单一真源 + 构建期注入（后端已有 `build.rs` 的 `BINGXI_RELEASE_VERSION` 通道，`:8-22`）。注意 Tauri `tauri.conf.json` 强制 semver 只收 3 段、小程序可 4 段的既有约束。

## 明确不做

- **不加多租户**：项目已删除租户隔离且不恢复，本计划任何条目不得以"缺租户"为由立项。
- **不引入微服务拆分**：单体的分层问题用断环解决，不按域拆进程。
- **不本地跑 cargo build/test/clippy**、不起 dev server、不实跑 Playwright——所有行为级验收走 CI。
- **不擅自补支付回调端点**（属待产品授权的功能补齐，不是补测）。
- **不改 `.github/workflows/ci-cd.yml` 的判定面**，除非当轮拿到明确授权（B2/C1 若需挂门会单独请示）。

## 建议的推进节奏

第 0 波 4 项可同轮全做（纯度量与文档）。第 1 波 B1–B4 互不依赖，可 4 路并行、各自独立成 commit，攒够 3–6 项同域修复再统一推送。第 2 波 C1 需要先出覆盖面清单再定 fail-closed 口径——那一步的结论会改变第 3 波 D1 的断环优先级，所以 C1 的清单必须先落。
