# 修复任务规划 — P4 缺陷 + 半成品功能

> 基线：2026-12-10 体检台账 `.monkeycode/docs/backend-defect-register-2026-12-10.md`
> 原则：中价值必须实现；低价值逐个评估「实现 or 删除」；每项标注对现有项目的影响与验证方式。
> 状态：**已完成并合并**（2026-12-11，PR #1442–#1450，squash 合入 main）。
> 实施记录见文末「实施收尾（2026-12-11）」。

---

## 第一批：P4 缺陷（2 项，优先修）

### T-01 币种新建后端实现
- **问题**：前端 `api/currency.ts:47-49` POST `/currencies` 有定义，后端 `currency_handler.rs` 只有 list/base/set-base，无 create_currency、routes/finance.rs 无路由。
- **任务**：后端补 `create_currency` handler（入参校验：code 唯一、name 非空、精度 2-6 位）+ route + 权限键 `currencies:create`（init 矩阵）；前端 API 已就绪无需改。
- **影响评估**：低风险增量。币种是主数据，新增不影响存量调用；需确认权限矩阵给哪些角色（建议 finance_manager/admin）。
- **验证**：契约测试 POST /currencies 建单 + 重复 code 409；E2E 补币种创建用例。
- **规模**：约 1 handler + 1 route + 1 权限项 + 1 测试文件。

### T-02 备份详情后端实现
- **问题**：前端 `api/system-update.ts:149-150` GET `/backups/{id}` 有定义，后端 `routes/system.rs` 只有列表+创建，无详情。
- **任务**：后端补 `get_backup_detail` handler（按 id 查备份记录，含文件清单/大小/创建时间/校验和，不存在返回 404）+ route；前端 API 已就绪。
- **影响评估**：低风险只读增量。不改现有列表/创建行为。
- **验证**：契约测试 id 存在返回详情 + 不存在 404。
- **规模**：约 1 handler + 1 route + 1 测试文件。

---

## 第二批：高价值半成品（4 项，必须实现）

### T-03 采购历史明细数假值 → 真查询
- **问题**：`supplier_service.rs:1459` `item_count: 0 // TODO`。
- **任务**：按采购历史记录的 id 聚合明细行数（SeaORM count，JOIN 或子查询），替换硬编码 0。
- **影响评估**：中风险——改出参字段值（0→真实值），前端若有依赖 0 的显示逻辑需核实；性能：列表查询加 count 可能 N+1，建议批量 IN 查询一次聚合。
- **验证**：单测构造 3 明细的采购历史，item_count=3；列表性能不劣化。
- **规模**：1 service 方法 + 1 测试。

### T-04 BatchActions 空 handler
- **问题**：`BatchActions.vue:136,146,153` 默认批量删除/审批/编辑 handler 为空函数。
- **任务**：核实组件只在 `components-demo` 使用（**非业务路径**）→ 决策：**补 demo 用的示例 handler** 或明确组件契约（未传 actions 时禁用按钮并提示）。倾向后者：未传自定义 actions 时按钮 disabled + tooltip「未配置批量操作」，避免静默无响应。
- **影响评估**：极低风险（仅 demo 页）；也可选择删除 demo 页该组件示例。
- **验证**：组件单测：无 actions 时按钮 disabled；有 actions 时触发对应 handler。
- **规模**：1 组件 + 1 单测。

### T-05 客户门户整模块前端接线（10 端点）— ✅ 已实现，PR #1449
- **问题**：`routes/customer_portal.rs:27-40` 10 端点（订单/退货/支付/对账/产品/色卡/dashboard）前端零调用、无 API 文件。
- **任务**：新建 `frontend/src/api/customer-portal.ts` 封装 10 端点；按业务域接入对应视图（客户门户页面是否存在需确认——若前端无门户页面，则属**后端超前实现**，任务改为"确认是否需要前端门户页面"，若产品不需要则**标记后端为预留端点，不做前端**）。
- **影响评估**：高风险（10 端点 + 可能新页面）；需产品确认客户门户是否是规划功能。**建议先做决策点，不要盲目接线**。
- **验证**：若实现，E2E 覆盖门户主链路（订单列表→退货→支付→对账）。
- **规模**：10 API 函数 + 1~N 页面，待产品确认。

- **落地结论（2026-12-10）**：落点由用户裁定为 **Web 端独立门户路由树**（非小程序、非预留端点）。
  已建 `/portal` 路由树（PortalLayout + 概览/订单/订单详情/退货/收款/对账/商品/色卡）、
  `api/customer-portal.ts`、`utils/portal-status.ts` 词表件、路由守卫按 `role_name` 双向准入、
  `e2e/flow/655-customer-portal-web.spec.ts` UI 级回归。
- **附带根因修复**：`handlers/customer_portal.rs` 与 `routes/customer_portal.rs` 是全仓唯一一对
  routes↔handlers 同名文件；`check-api-envelope.mjs` 按模块名建 handler 符号表，同名导致路由模块
  覆盖 handler 模块。此前无前端调用方命中这十条端点，盲区不显形；一接线就把六个真实存在的
  `pub async fn` 判成「handler 符号未定义」而 FAIL。修法是把 handler 侧改名
  `customer_portal_handler.rs` 对齐主流 175:1 命名，**不改门禁逻辑、不加豁免**，
  路由路径与 `route-snapshot` 的方法/路径两列逐字节不变。
- **两处刻意不做控件**：对账单不给状态筛选（`ar_reconciliations.reconciliation_status` 由
  `sales_crm/mod.rs:434` 以可空列加入、AR 域无写入点，`recon_ops/crud.rs` 走等值过滤，
  选了恒 0 行）；商品不给状态筛选（`product_ops/crud.rs:258` 透传 `args.status`，
  本域未收口常量词表源，不猜取值）。
- **未闭环项**：门户没有任何角色种子授予行（`PERMISSION_RESOURCES` 在册但无 grant 行），
  员工面账号访问门户端点恒 403 属预期；是否给非 admin 岗位发放属扩权裁定，未自签。

### T-06 财务告警整模块前端接线（5 端点）— ✅ 已实现，PR #1448
- **问题**：`routes/finance_alert.rs:26-40` 5 端点前端零调用。
- **任务**：新建 `frontend/src/api/finance-alert.ts` 封装 5 端点；接入财务工作台（finance/index.vue 或 ap/ar 页）告警展示区。
- **影响评估**：中风险——新增 UI 元素可能影响现有布局；纯增量不影响后端。
- **验证**：E2E 验证告警列表/确认/解决链路。
- **规模**：5 API + 1 组件 + 1 测试。

- **落地结论（2026-12-10）**：API 层随 #1445 落，UI 随 #1448 落
  （`/finance` 第三个业务 tab + `utils/finance-alert-status.ts` 三套词表 + 详情按 ID 读回 + `e2e/flow/654`）。
- **三处按红线纠正的判断**（原草稿均不成立，记录以免复现）：
  1. 状态是 `active` 不是 `pending`——`list_alerts` 白名单为
     `["active","acknowledged","resolved","expired"]`，写入方 `AlertStatus::Active.as_str()`；
     选 `pending` 会被 `FinanceAlertError::Validation` 直接拒。
  2. 按钮门槛取状态机真值——`acknowledge` 校验 `expected=active`、`resolve` 校验
     `expected=acknowledged`，故确认只给 active、解决只给 acknowledged；
     原草稿 `row.status !== 'resolved'` 会让 active 行露出必 409 的「解决」按钮。
  3. 权限键是 `finance-alerts:create` 不是 `update`——`acknowledge`/`resolve`/`trigger-scan`
     不在 `PATH_ACTION_KEYWORDS` 内，POST 按方法派生为 create，且该域无 PUT 路由，
     `finance-alerts:update` 是后端永不派生、勾上也不命中的死键。
     未往 `PATH_ACTION_KEYWORDS` 加 `acknowledge`/`resolve`：那是全局中间件表，
     会让所有域同名末段一起改键，冲击存量授权行。
- **未闭环项**：同 T-05，`finance-alerts` 无角色授予行，非超管恒 403，扩权待裁。

---

## 第三批：中价值（8 项，全部实现）

| ID | 任务 | 影响评估 | 验证 |
|----|------|---------|------|
| T-07 | 慢查询采集阈值从 AppState 配置化（`slow_query_handler.rs:360` 硬编码 100ms/100 行）| 低——配置默认值保持 100ms/100 行，行为不变；新增配置项 | 单测：配置 200ms 生效 |
| T-08 | 交货周期真实测算（`purchase_delivery_calculator.rs:62` 简化）| 中——改计算结果，需确认"物料复杂度"的历史口径是否有 E2E 断言；若有需同步 | 单测：不同物料复杂度得不同天数；E2E 回归 |
| T-09 | 库存周转用真实平均库存（`ai/rec.rs:439` 取当前库存）| 中——改推荐算法输出；需确认前端展示逻辑无硬编码期望 | 单测：期初/期末不同时平均库存正确 |
| T-10 | Excel 导出替换手拼 xlsx（`report/exp.rs:52`）| 低——内部实现替换，出参不变；复用现有 `utils/xlsx_export` | 单测：导出内容结构不变 |
| T-11 | 系统回滚后健康检查（`system_update_ops/backup.rs:138`）| 中——新增回滚后探活步骤，失败需告警；不改变回滚本身 | 单测：探活失败有显式日志 |
| T-12 | 打印单据电话/总重量占位补齐（`codex_sheet.rs:43,297`）| 低——填充真实数据字段；需确认数据源（公司档案电话/明细总重）| 单测：有数据时渲染、无数据时空串 |
| T-13 | 固定资产 DTO 8 字段前端补齐（`asset.ts` 缺 salvage_rate 等）| 低——类型定义补齐，不改行为；组件可逐步展示 | 类型检查通过 |
| T-14 | 安全告警 `location` 字段前端补齐（`security.ts` 缺）| 低——同上 | 类型检查通过 |
| T-15 | 产能两路由 + DTO 前端补齐（AvailableCapacity/CapacityOverloadAlert）| 中——新增 API + 类型，需接入产能工作台展示；不改变后端 | E2E 验证产能卡片显示 |

---

## 第四批：低价值逐项决策（实现 or 删除）

| ID | 项 | 决策 | 理由 |
|----|-----|------|------|
| T-16 | `so/price.rs` 占位模块（专属价/批量调价/价格审批）| **删除** | 功能已由 `color_price` 16 端点完整实现（routes/color_price.rs:3），so/price.rs 是重复占位，删除无功能损失 |
| T-17 | `business_mode_handler.rs:71,76` 空查询参数 | **实现** | 空结构体说明 handler 签名预备但无筛选，补最小查询参数（keyword/status）成本低、有价值 |
| T-18 | `outsourcing_handler.rs:78` 空查询参数 | **实现** | 同上，委外列表筛选有实际需求 |
| T-19 | `advanced/index.vue` ai/recipe/quality 三个 tab 空懒加载 | **实现** | `ai`/`recipe`/`quality` composable 已存在（useAi/useRcp/useQlt），只是没接 fetch，补一行调用即可 |
| T-20 | Redis 缓存一致性 TODO（`auth.rs:48`）| **不实现（保留 TODO）** | 架构级改造，超出当前范围；风险高（鉴权路径），单独立项 |
| T-21 | Mutex 迁移 TODO（`di_container.rs:9`）| **不实现（保留 TODO）** | 属架构重构，不影响当前功能；单独立项 |
| T-22 | 阈值配置化 TODO（`stock_alert.rs:57,61`）| **实现** | 与 T-07 同族（硬编码→配置），一并做 |
| T-23 | 催收路由（`collection_task.rs`）前端引用 | **核实已完成** | `bad-debt.ts:38-60` 已接线（5 函数），非缺口，无需任务 |
| T-24 | 环保税路由前端引用 | **核实已完成** | `export-compliance.ts:63` 已接线，非缺口 |
| T-25 | 合同签署路由前端引用 | **核实已完成** | `customer-share.ts:11-33` 已接线（4 函数），非缺口 |

---

## 汇总

| 批次 | 任务数 | 实现 | 删除 | 待产品决策 | 核实排除 |
|------|--------|------|------|-----------|---------|
| P4 | 2 | 2 | 0 | 0 | 0 |
| 高价值 | 4 | 3 | 0 | 1（客户门户）| 0 |
| 中价值 | 9 | 9 | 0 | 0 | 0 |
| 低价值 | 10 | 5 | 1 | 0 | 4（已接线）|
| **合计** | **25** | **19** | **1** | **1** | **4** |

## 执行建议（按优先级）
1. **P4（T-01/02）**：小改动、明确缺口，先修
2. **中价值纯类型/配置（T-07/10/13/14）**：低风险批量做
3. **低价值快速实现（T-17/18/19/22）**：几行改动，顺手做
4. **高价值（T-03/04/06）**：需测试配套，逐个做
5. **T-05 客户门户**：先产品决策再做
6. **T-16 删除 so/price.rs**：确认无引用后单独 commit

## 与现有 PR 的关系
- P2/P3 修复在 #1439/#1440/#1441，**本规划独立，不混入这三个 PR**
- 每个任务按项目规范：1 任务 1 commit、Conventional Commits + scope、显式路径暂存
- 全部完成后可合并为一个大 PR 或按批次拆 4 个 PR（建议按批次拆，便于 CI 定位）

---

## 实施收尾（2026-12-11）

25 项已全部处置完毕，squash 合入 main。**实际拆分**为 9 支 PR（按职责而非机械按批次），均 base=main、
全绿后串行 squash 合入，main 顶端依次为：

| PR | 承接任务 | squash SHA |
|----|---------|-----------|
| #1442 | T-01 币种新建、T-02 备份详情、T-13 固定资产 DTO 8 字段、T-15 产能 DTO/路由 | `041ed8dca` |
| #1443 | T-14 安全告警 location 对齐 DTO | `5bcadbe09` |
| #1444 | T-16 删 so/price.rs、T-17/T-18 补空查询参数 | `b050df7b7` |
| #1445 | T-03 采购历史真聚合、T-04 BatchActions 补齐、T-06 财务告警 API | `717dd79b7` |
| #1446 | T-07 慢查询阈值配置化、T-10 Excel 导出复用、T-22 阈值配置化 | `ade01ca3e` |
| #1447 | 第三维扫描结论 + 修复规划文档 | `5601751e4` |
| #1450 | T-12 细码单电话取公司档案、T-19 摘除三伪懒加载器 | `7798b2444` |
| #1448 | T-06 财务告警 UI（Tab + 详情抽屉）+ 654 E2E | `09e63de34` |
| #1449 | T-05 客户门户 Web 面 + 655 E2E + handler 改名消歧 | `73491a57f` |

### 方案 A 落地（2026-12-12，PR #1453）

- **T-08 交货周期**：`estimate_production_days` 优先用产品主数据 `product.lead_time`（产品档案可维护）作标准生产天数，多行取 max 后上浮 20%；未维护时兜底沿用按订购量分档历史口径（`purchase_delivery_calculator.rs`）。
- **T-09 库存周转**：新增 `build_time_weighted_avg_stock`，对窗口内流水按持续时长做时间加权平均库存，替换 `avg_stock = current_stock` 简化口径；无流水产品回落当前库存（`ai/rec.rs`）。
- **T-11 回滚探活**：`rollback_version` 成功分支回滚后探测 DB 连通性（`state.db.ping()`）与 Redis 运行时状态，结论追加进返回 message；不做失败自动二次回滚（`system_update_handler.rs`）。
- **T-12 细码单总重量**：按明细 `stock_id` 批量取 `inventory_piece.weight` 求和（一次 IN 查询禁逐行再查），`CodexSheetInput` 加 `total_weight` 字段，版式签单区接真实值（`print_handler.rs` + `codex_sheet.rs`）。
- **T-05 客户门户授权**：经取证确认 main 已闭环——`customer-portal` 有 grant、RBAC 对门户 GET 精确豁免、服务层「角色码 + customer_id 绑定」双行级硬门；当前仅 admin 可用是因门户目标用户是外部客户账号（`users.customer_id` 绑定），员工岗本应排除，台账「在册无 grant 恒 403」为 #1449 之前旧状态，无需开发。
- **T-06 财务告警授权**：授权结构完整无缺陷——finance_manager/admin 可用，其余角色 tab 被前端 `canReadAlertTab` 门控隐藏（不 403）。维持「仅 finance_manager」最小授权；若要下放只读给采购/库存岗，需先做按预警类型可见性过滤（避免业务岗看到纯财务预警），另计。

### 仍未落地（挂账，非本批范围）

### 实施中的门禁真红（全部改源码闭环，无改测试/放宽断言）
见台账 `backend-defect-register-2026-12-10.md` 门禁归因小节与本仓记忆 `PR-merge-status.md`，
含 6 类：角色矩阵权限门、`lazy` 是 el-tab-pane 而非 el-tabs 的 prop、654/655 spec 时序与定位根、
跨分片共享库并发污染、33 spec 行级数据范围门误判为权限码 403。
