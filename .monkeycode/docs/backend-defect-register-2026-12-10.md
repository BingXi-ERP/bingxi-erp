# 后端缺陷台账 — 2026-12-10 深度体检

> 本文档汇总 2026-12-10 对 `main`（基线 `6214e598f`）的全方位深度体检发现。
> 所有条目均可复现，证据含 `文件:行号`。状态列：`确证` / `待核实` / `已核实良性` / `已修复`。
> 维护规则：修复时更新状态并补一行「处理记录（PR/commit）」，不删除历史条目。

## 元信息

| 项 | 值 |
|----|-----|
| 基线 | `origin/main` @ `6214e598f` |
| 体检日期 | 2026-12-10 |
| 方法 | 静态扫描（node 脚本切分 `#[cfg(test)]`）+ 关键点人工取证 + 本地门禁实跑 |
| 范围 | 后端 handler 199 / service 454 / model 372 / route 47 / 迁移 70 域 144 子迁移；前端 view 380 / api 127 / E2E 659 |
| 边界 | 后端类型编译与 E2E 运行时真绿依赖远程 CI（本地不可跑） |

## 问题总览

| 级别 | 数量 | 说明 |
|------|------|------|
| P0 | 0 | 无 |
| P1 | 0 | 无 |
| P2 | 1 类（6 域） | 生产域状态机 TOCTOU 并发，偏离既定标准范式 |
| P3 | 3 | 脆弱写法，当前安全但易随 schema 变化出错 |
| P4 | 2 | 已登记功能缺口 / 历史勘误 |
| ENV | 1 | Windows 本地工具链路径限制 |

---

## P2 — 生产域状态机 TOCTOU 并发（系统性，6 域）

### 判定依据：偏离既定标准范式

本项目**正确的并发状态变更范式**（标杆，已实现）：

```rust
// sales_contract_service.rs:617-687（so/contract/delivery/order_crud/ap_invoice/
// purchase_receipt/production_order/quotation/voucher/ar/po/inv 均遵循）
let txn = db.begin().await?;
let model = Entity::find_by_id(id).lock_exclusive().one(&txn).await?...; // 行锁读
if model.status != EXPECTED { return Err(...); }                         // 校验
update(model).exec(&txn).await?;                                         // 同事务写
txn.commit().await?;
```

**缺陷范式**（以下 6 域，独立读 + 应用层校验 + 无条件 update，无事务无锁）：

```rust
let model = self.get_by_id(id).await?;        // 独立查询，无锁
if model.status != EXPECTED { return Err(...); } // 校验基于过期快照
active.status = Set(NEXT);
active.update(&*self.db).await?;              // UPDATE ... WHERE id=? ，不带 status
```

### P2-1 `dye_batch` 回修单（已详细取证）

- **位置**：[rework.rs:164-196](file:///E:/work/bingxi/repo1/backend/src/services/dye_batch_state_machine_ops/rework.rs#L164)（complete_rework / cancel_rework）、approve/start 同模式（:127-161）；handler 无事务 [dye_batch_state_machine_handler.rs:318-350](file:///E:/work/bingxi/repo1/backend/src/handlers/dye_batch_state_machine_handler.rs#L318)
- **并发场景**：complete_rework（IN_PROGRESS→COMPLETED）与 cancel_rework（非终态→CANCELLED）同时读 IN_PROGRESS 通过校验，后写覆盖先写 → 已完成回修单被取消
- **影响**：单条状态错乱（lost update），非批量损坏
- **修复**：update 加 `WHERE id=? AND status=expected` 乐观锁并检查 affected_rows；或 handler 包 `begin()+lock_exclusive`
- **状态**：确证

### P2-2 其余 5 个 0 锁域（逐点核实结果）

| ID | 域 | 已核实方法（均为"独立读→校验→无条件 update"，无 lock_exclusive） | handler txn | service lock | 状态 |
|----|-----|------|-------------|--------------|------|
| P2-2 | `chemical_ops` | [requisition.rs:204-267](file:///E:/work/bingxi/repo1/backend/src/services/chemical_ops/requisition.rs#L204) `approve/issue/close/cancel`（仅 create 有 txn） | 0 | 0 | 确证 |
| P2-3 | `energy_ops` | [allocation_record.rs](file:///E:/work/bingxi/repo1/backend/src/services/energy_ops/allocation_record.rs#L275) `delete/confirm/cancel`；[consumption.rs](file:///E:/work/bingxi/repo1/backend/src/services/energy_ops/consumption.rs#L400) `delete/confirm/cancel` | 0 | 0 | 确证 |
| P2-4 | `wage_ops` | [record.rs:141-190](file:///E:/work/bingxi/repo1/backend/src/services/wage_ops/record.rs#L141) `delete/confirm/cancel`。**confirm 额外高危**：状态校验无锁且副作用（过账/凭证生成）在状态写入前，并发双确认可**双过账** | 0 | 0 | 确证（confirm 含副作用放大） |
| P2-5 | `flow_card_ops` | [card_state.rs:100-145](file:///E:/work/bingxi/repo1/backend/src/services/flow_card_ops/card_state.rs#L100) `start_inspecting/complete/ship/...` 全状态机方法 TOCTOU（create/feedback 有 txn，状态机无） | 0 | 0 | 确证 |
| P2-6 | `outsourcing_ops` | [order.rs:530-575](file:///E:/work/bingxi/repo1/backend/src/services/outsourcing_ops/order.rs#L530) `issue_order`：状态读在 txn 外+无锁（虽有 txn+CAS 占用匹号下游防护）；[order.rs:663-720](file:///E:/work/bingxi/repo1/backend/src/services/outsourcing_ops/order.rs#L663) `settle` 同模式；`close_order`/`cancel`（非占用分支）纯 TOCTOU 无 txn 无锁 | 0 | 部分 | 确证（混合：部分有 txn 但状态门在 txn 外） |

> 全域分级：**有锁正确** `ar(9/26/3), ar_ops(7/11/6), inv(8/7/13), so(16/29/17), voucher_ops(7/19/6), quotation_ops(3/5/2), lab_dip_ops(4/2/2), customer_ops(6/10/1), crm(11/3/1), purchase_receipt_ops(10/21/*), ap_invoice_ops(8/15/*), production_order_ops(10/17/*), fixed_asset(*/lock成对/*)`。
> **缺陷**：dye_batch / chemical / energy / wage / flow_card / outsourcing（上表）。`production_recipe_ops.delete`（[recipe_crud.rs:264-273](file:///E:/work/bingxi/repo1/backend/src/services/production_recipe_ops/recipe_crud.rs#L264)）有 txn 但状态读无 lock_exclusive（低危，删除冲突）。`lab_dip_ops`/`quotation_ops` 关键路径已核实有 `begin+lock_exclusive`。

---

## P3 — 脆弱写法（当前安全，schema 变化即出错）

### P3-1 四处 "Model→ActiveModel 后 unwrap"

| 位置 | 写法 | 当前安全原因 | 风险 |
|------|------|------------|------|
| [role_change_approval_service.rs:228](file:///E:/work/bingxi/repo1/backend/src/services/role_change_approval_service.rs#L228) | `active.current_level.clone().unwrap()` | Model `current_level: i32`（非 Option） | 列改可空即 panic |
| [sku_mapping_service.rs:612](file:///E:/work/bingxi/repo1/backend/src/services/sku_mapping_service.rs#L612)（+613/617） | `active.is_primary.unwrap()` 等 | `is_primary:bool`/`priority:i32`/`is_enabled:bool` 非 Option | 同上 |
| [supplier_product_color_service.rs:169](file:///E:/work/bingxi/repo1/backend/src/services/supplier_product_color_service.rs#L169) | `active.is_enabled.unwrap()` | `is_enabled: bool` | 同上 |
| [supplier_product_service.rs:171](file:///E:/work/bingxi/repo1/backend/src/services/supplier_product_service.rs#L171) | `active.is_enabled.unwrap()` | `is_enabled: bool` | 同上 |

- **修复**：改 `unwrap_or_default()` 或用 `if let ActiveValue::Unchanged(v)/Set(v)` 取默认
- **状态**：确证（脆弱，非现存 bug）

### P3-2 `crm/opp.rs` 守卫变量与 unwrap 变量不一致

- **位置**：[opp.rs:1051-1054](file:///E:/work/bingxi/repo1/backend/src/services/crm/opp.rs#L1051)
- **描述**：`if let (Some(_s), Some(_e)) = (start_dt, end_dt)` 守卫 `start_dt`，却 `.unwrap()` 的是 `start_date`/`end_date`。因 [opp.rs:972-984](file:///E:/work/bingxi/repo1/backend/src/services/crm/opp.rs#L972) 的 `match (Some,Some)=>(Some,Some)` 保证二者等价，当前**安全**。
- **修复**：unwrap `_s`/`_e`（即 `start_dt`/`end_dt`），使名实一致，降低误读
- **状态**：确证（可读性/可维护性）

### P3-3 `rls_dept` 回滚空实现（历史勘误，已发布不可改写）

- **位置**：[rls_dept/mod.rs:232-237](file:///E:/work/bingxi/repo1/backend/migration/src/domain/rls_dept/mod.rs#L232)（注释称"恢复 finance 域原策略"，函数体实为 `Ok(())`）
- **影响**：该迁移不可回滚，仅可前向修复；已在 [rls_dept_user_sync/mod.rs](file:///E:/work/bingxi/repo1/backend/migration/src/domain/rls_dept_user_sync/mod.rs) 头注释固化事实
- **修复**：不改写已发布迁移；如需回滚走前向修复（重跑 finance 域策略段或手工 DROP/CREATE POLICY）
- **状态**：确证（已知不可逆，文档已记录）

### P3-4 产品色号/供应商色号 并发重复（无 DB 唯一约束 + 查重无锁）

- **位置**：[product_ops/color.rs:63-104](file:///E:/work/bingxi/repo1/backend/src/services/product_ops/color.rs#L63)（`create_product_color` 独立 `find().one()` 查重后独立 `insert`，无事务无锁）；注释自陈"供应商色号同范式"（`supplier_product_color_service` 同模式）
- **风险**：`product_colors(product_id, color_no)` 库级**无**唯一约束（注释明确不补，因存量重复会挡建约束），并发两请求同时通过查重 → 静默落重复色号行
- **对比**：客户手工编码查重走**事务内 `lock_exclusive`**（[customer_ops/crud.rs:46](file:///E:/work/bingxi/repo1/backend/src/services/customer_ops/crud.rs#L46) 正确范式），色号查重未加锁
- **修复**：查重查询纳入事务 + `lock_exclusive`（照 customer 范式），或补 `(product_id, color_no)` 部分唯一约束（需先清存量重复）
- **状态**：确证（P3，低概率并发，影响为重复主数据行而非状态错乱）

---

## P4 — 已登记功能缺口 / 文档

### P4-1 两条前端调用无后端实现（check-api-paths 显式登记）

| 前端调用 | 原因 | 位置 |
|---------|------|------|
| `/api/v1/erp/currencies POST` | 后端 `currency_handler` 无 `create_currency`，币种只读+设本位币 | [frontend/src/api/currency.ts](file:///E:/work/bingxi/repo1/frontend/src/api/currency.ts) |
| `/api/v1/erp/system-update/backups/* GET` | 后端仅有备份列表，无备份详情 | [frontend/src/api/system-update.ts](file:///E:/work/bingxi/repo1/frontend/src/api/system-update.ts) |

- **状态**：**已实现并合并 #1442**（`041ed8dca`，2026-12-11）。核实证据：
  - 后端 `create_currency` 与 `POST /currencies` 挂载已在 #1442 head（`5151c39ba`）落地，
    并补了 code 唯一性前置校验与本位币互斥（同支一个事务内完成）。
  - `routes/mod.rs:274` 已注册 `/system-update/backups/{id}`，`system_update_handler.rs::get_backup_task`
    出参为 SystemBackup 对象；`frontend/e2e/flow/41-system-update-contract.spec.ts` 配套新增详情用例
    （正项逐键对齐列表行 + 负项恒断 404），不是用 `test.skip` 绕开配对门。
  - **合并后门禁已收口**：`check-api-paths.mjs::KNOWN_GAPS` 的 currencies POST、backups GET
    两条 G 类登记已摘除（#1442 补齐后端后 `be.has(key)` 为 true，属冗余死登记），
    摘后门禁实测 `A 类=0 / 已登记功能缺口=0`。

---

## ENV — 本地环境限制

### ENV-1 Windows `cargo fmt --all` 路径超长

- **现象**：`cargo fmt --all -- --check` 报 `os error 206 文件名或扩展名太长`
- **影响**：仅本地；CI（Linux）不受影响。本地可用 `rustfmt --edition 2021 --check <file>` 逐文件替代
- **状态**：环境事实（非代码缺陷）

---

## 已核实良性（防止后续重复排查，含证据）

| 项 | 结论 | 证据 |
|----|------|------|
| 生产代码 unwrap/expect | 57 处，**零可被外部输入触发 panic** | 4 处高危全部验证安全（见 P3-1/2）；其余为常量正则/NaiveTime 0 点/HeaderValue/前置守卫/fail-closed 校验；测试代码 398 处已排除 |
| 单据号生成并发 | 健壮 | `pg_advisory_xact_lock` + `lock_exclusive` + `max(...)+1` + UNIQUE 冲突重试同事务（[number_generator.rs:243-434](file:///E:/work/bingxi/repo1/backend/src/utils/number_generator.rs#L243)） |
| 库存扣减超卖 | 教科书级双保险 | `SELECT ... FOR UPDATE` + 防御性 `UPDATE WHERE quantity_available >= 扣减量`（[so/delivery_ops/inventory.rs:270-329](file:///E:/work/bingxi/repo1/backend/src/services/so/delivery_ops/inventory.rs#L270)） |
| 凭证/工资/委外无行级范围门 | 业务正确 | 权限键 RBAC 保护（`vouchers:read`→会计/财务经理；`wages:read`→cost_accountant；`outsourcing-orders:read`→成本会计需全量核算），集中调度/核算岗需全量视图 |
| 销售域数据范围 | 四重保护 | handler 8+ 处 `to_data_scope_context` + service `apply_department_scope`+`check_resource_owner` + RLS（sales_orders 在 RLS 5 表内） |
| crm 域 23 处 f64 | 无金额泄漏 | 全为转化率 `*100.0` / RFM 评分 / 分档阈值，非金额传输 |
| 静默失败 `let _=` | 良性 | 全局 5 处 `let _=...await?` 均带 `?` 传播；2 处真吞错（慢查询告警"尽力而为"、调度任务内部已写台账+`tracing::warn`） |
| model 层金额 f64 | 无 | 仅 trend 百分比 / progress / execution_time 等度量值用 f64 |
| 数据库迁移完整性 | 98% 健康 | 74/74 域 up+down、144/144 子迁移完整、80 迁移名唯一、链序正确、231 处 RAISE EXCEPTION 守卫、93 处 ON CONFLICT |
| 静态门禁 | 全绿 | check-i18n/contract/envelope/route-mount/route-snapshot(1852端点)/api-paths/api-request + vue-tsc(Exit 0) |
| CI 门禁完整性 | 100% | 28 个 job 全部在 `ci-cleanup-retry.needs`，无遗漏无多余 |
| **auth 鉴权核心** | 健壮 | Argon2 密码哈希（[auth.rs:145](file:///E:/work/bingxi/repo1/backend/src/services/auth_service_ops/auth.rs#L145)）+ JWT jti 黑名单/用户级吊销/登出与刷新旋转吊销/middleware 每请求校验（[jti.rs:1-18](file:///E:/work/bingxi/repo1/backend/src/services/auth_service_ops/jti.rs#L1)）+ per-IP/per-username 双阈值登录锁定、DB 错误 fail-safe 不放行（[auth_handler.rs:639-667](file:///E:/work/bingxi/repo1/backend/src/handlers/auth_handler.rs#L639)） |
| **AP/AR 资金勾稽** | 双侧对称健康 | 自动核销 `min(remaining, unpaid)` 贪心双递减不超核销（[ap_verification_service.rs:202](file:///E:/work/bingxi/repo1/backend/src/services/ap_verification_service.rs#L202)、[ar/collection.rs:361](file:///E:/work/bingxi/repo1/backend/src/services/ar_ops/collection.rs#L361)）；AP 手工核销显式 `verify_amount > unpaid_amount` 拒绝超核销（[ap_verification_service.rs:445](file:///E:/work/bingxi/repo1/backend/src/services/ap_verification_service.rs#L445)） |
| **采购收货勾稽** | 健壮 | 超收按 `订单量×(1+容差)` 上界界外拒绝且点名（[purchase_receipt_ops/crud.rs:201-268](file:///E:/work/bingxi/repo1/backend/src/services/purchase_receipt_ops/crud.rs#L201)）；总额=Σ明细 Decimal 累加；**create/update/delete/明细操作均 `begin()+lock_exclusive` 成对**（crud/items 全路径） |
| **正确范式对照域** | 事务+锁成对 | `so`/`sales_contract`/`ap_invoice_ops`/`ar`/`ar_ops`/`po`/`inv`/`voucher_ops`/`quotation_ops`/`production_order_ops`/`purchase_receipt_ops`/`fixed_asset`/`lab_dip_ops`/`customer_ops`/`crm` 均有 `begin()+lock_exclusive`（脚本+抽样验证） |

---

## 后续深挖计划（尚未逐点人工定性的域）

以下域已完成机械扫描（无 P0/P1 信号，多为分析类 f64 合理或已有充分锁/门），待逐点人工深审：
`ai`、`bi_analysis_ops`、`report`、`import_export_ops`、`init_service_ops`、`event_bus_ops`、`product_ops`、`customer_ops`、`lab_dip_ops`、`purchase_receipt_ops`、`quotation_ops`、`production_order_ops`、`production_recipe_ops`、`business_mode_ops`、`inventory_finance_bridge_ops`、`fixed_asset`、`security`、`print_service`/`print_dispatch`（#1437 已修导出根因，待回归确认）。

**已完成深挖**：`auth`（鉴权核心）、`ap_invoice_ops`（资金勾稽）、`so`/`sales_contract`（数据范围+锁范式标杆）、`outsourcing`/`voucher`/`wage`（无行级门业务正确性）、`dye_batch`/`chemical_ops`（TOCTOU 取证）。

优先顺序：`purchase_receipt_ops`（收货勾稽）→ `product_ops`/`customer_ops`（主数据唯一性）→ 其余。

---

## 未完成/半成品功能清单（2026-12-10 深度扫描）

> 来源：3 个 Explore 子代理并行深挖（未完成标记/API 契约缺口/数据库与功能域半成品）。
> 本清单记录"存在但没做完"的功能，供后续排期；与前述 P0-P3 缺陷分开管理。

### A. 高价值半成品（真功能缺失/假数据）

| 位置 | 问题 | 分类 |
|------|------|------|
| `backend/src/services/supplier_service.rs:1459` | `item_count: 0 // TODO: 查询明细数量`，采购历史明细数硬编码假值 | 假数据 → **已修 #1445**（真实聚合） |
| `frontend/src/components/BatchActions.vue:136,146,153` | 默认批量删除/审批/编辑 handler 均为空函数，未传自定义 actions 时点击无效 | 空实现 → **已修 #1445**（BatchActions 补齐） |
| `frontend/src/api/currency.ts:47-49` | POST `/currencies` 前端定义，后端 `currency_handler.rs` 无 create_currency、routes/finance.rs 无此路由 | API 缺口 → **已修 #1442** |
| `frontend/src/api/system-update.ts:149-150` | GET `/backups/{id}` 前端定义，后端 system.rs 无详情路由 | API 缺口 → **已修 #1442** |
| `backend/src/api/contract-template.ts:98,101,104,107,110,116,122,135` | 合同模板 8 个写 API 前端零调用（视图只接了列表/详情/activate） | 未接线 |
| `backend/src/routes/customer_portal.rs:27-40` | 客户门户 10 端点（订单/退货/支付/对账/产品/色卡/dashboard）前端无 API 文件、零调用 | 整模块未接线 → **已修 #1449** |
| `backend/src/routes/finance_alert.rs:26-40` | 财务告警 6 端点前端零调用 | 整模块未接线 → **已修 #1445(API)+#1448(UI)** |
| `backend/src/routes/production.rs:719,727` + `models/dto/capacity_dto.rs:11,27` | 产能两路由前端零调用；AvailableCapacity/CapacityOverloadAlert DTO 前端 capacity.ts 无定义 | 双缺口 → **已修 #1445** |

#### 接线时暴露的门禁盲区：routes 与 handlers 同名模块

- **现象**：给 `/customer-portal/*` 加前端调用点后，`scripts/check-api-envelope.mjs` 把
  `customer_portal::list_portal_orders` 等六个 handler 判为「handler 符号未定义」并 FAIL；
  而这六个 `pub async fn` 在 `backend/src/handlers/customer_portal.rs` 中真实存在。
- **根因**：该门按**模块名**建 handler 符号表（脚本头明确"绝不为凑答案按裸函数名全局回退，
  那条假判定路径本文件已写明教训"）。`backend/src/handlers/customer_portal.rs` 与
  `backend/src/routes/customer_portal.rs` 是全仓 **routes↔handlers 唯一一对同名文件**
  （其余 175 个 handler 均为 `<域>_handler.rs`），同名导致路由模块覆盖 handler 模块。
  此前没有前端调用方命中这十条端点，符号解析根本不发生，盲区长期不显形。
- **判责**：源码侧命名不规范，不是门禁过严。**不改门判定逻辑、不加豁免、不放宽断言**，
  而是把 handler 侧改名 `customer_portal_handler.rs` 对齐主流命名（#1449 提交 1）。
  路由 nest 前缀与十条路径逐字节不变，`route-snapshot.txt` 只有 handler 符号列变化
  （方法+路径两列 diff 为空）。
- **可复用判据**：静态门突然把**确实存在**的符号判成"未定义"时，先查是否存在
  `handlers/<x>.rs` 与 `routes/<x>.rs` 同名，而不是先怀疑门坏了。

#### 修复批次里两次门禁真红的归因（都不是 flaky，不可重跑蒙过）

| 门 | 现象 | 根因 | 处置 |
|----|------|------|------|
| 📝 注释规范性检查（#1446） | `结论：FAIL（失败项 1）`，硬红档命中 3 处 | 该门对 **diff 面的新增/修改行**按禁止形态判定（R2.批次号 / R2.v编号 / R3.run号 / R1.看板引用 / R4.md章节引用），**存量有基线豁免、改动行没有**。本支改到 `stock_alert.rs` 的阈值 doc 注释，把里面原本就违规的「批次 126 v8 复审 P2 修复」「v11 批次 144 P1-4/P1-5 新增」带进了 diff 面 | 按行为口径重写该文件全部同类注释（阈值判定条件 + 运行期取值走哪个函数），不删注释、不改门禁、不加豁免 |
| 🔍 Rust Clippy（#1445） | `基线警告数: 4274 / 新增警告数: 1 → ❌ CI 失败` | 主 clippy 退出码是 **0**，红在**告警棘轮**：批量计数改动加了 `FromQueryResult` 导入，但实际用 `select_only().column(X).into_tuple::<i32>()` 只取单列元组，`i32` 的 `FromQueryResult` 由 sea-orm 内部实现，本文件没有 `derive(FromQueryResult)` 目标 → 冗余导入 | 摘除该导入（源码问题，不是把基线调高），`rustfmt --check` 后复推 |

**可复用判据两条**：

1. 判 clippy 红要先看**是主运行退出码还是棘轮计数**——日志里 `主 clippy 退出码: 0` 与
   `新增警告数: N` 是两件事，后者才是本仓 CI 的红源；棘轮只比 `^(warning|error):` 摘要行。
2. 注释棘轮是 **diff-only 硬红**：只要改动行落在注释禁止形态上就必红，与"本支没写新注释"无关。
   因此在既有含「批次 N / vM」措辞的文件里做无关修改时，必须顺手把所触行改为行为口径。

### B. 中价值（简化实现/字段缺失）

| 位置 | 问题 | 状态 |
|------|------|------|
| `backend/src/handlers/slow_query_handler.rs:360` | 采集阈值硬编码 100ms/100 行，TODO 从 AppState 读 | **已修 #1446**（阈值环境变量化） |
| `backend/src/services/purchase_delivery_calculator.rs:62` | 交货周期按"物料复杂度"简化，非真实测算 | 未修（待交货周期口径裁定，T-08） |
| `backend/src/services/ai/rec.rs:439` | 平均库存取当前库存，库存周转计算失真 | 未修（待平均库存口径裁定，T-09） |
| `backend/src/services/report/exp.rs:52` | Excel 导出"简化实现"手拼 xlsx | **已修 #1446**（复用 utils/xlsx_export） |
| `backend/src/services/system_update_ops/backup.rs:138` | 回滚后无健康检查，TODO 自动探活 | 未修（T-11 待排期） |
| `backend/src/services/print_service/codex_sheet.rs:43,297` | 电话、总重量占位留空 | **电话已修 #1450**（取公司档案）；总重量仍占位 |
| `backend/src/services/fixed_asset_service.rs:72-85` vs `frontend/src/api/asset.ts:7-37` | salvage_rate/depreciable_value/monthly_depreciation/in_service_date 等 8 字段前端未定义 | **已修 #1442**（asset.ts 补 8 字段类型） |
| `backend/src/handlers/login_security_handler.rs:90` vs `frontend/src/api/security.ts:45-53` | location 字段前端未定义 | **已修 #1443**（security.ts 对齐 DTO） |

### C. 低价值（占位模块/技术债 TODO）

- `backend/src/services/so/price.rs:3`：纯占位模块（专属价目表/批量调价/价格审批未实现）→ **已删除 #1444**（功能由 `color_price` 16 端点完整实现）
- `backend/src/handlers/business_mode_handler.rs:71,76`、`outsourcing_handler.rs:78`：空查询参数结构体 → **已补查询参数 #1444**
- `frontend/src/views/advanced/index.vue:102,104,105`：ai/recipe/quality 三个 tab 懒加载空函数 → **已实现 #1450**（接 useAi/useRcp/useQlt）
- Redis 缓存一致性（`middleware/auth.rs:48`）、Mutex 迁移（`utils/di_container.rs:9`）→ **保留 TODO**（架构级，单独立项）
- `stock_alert.rs:57,61` 阈值配置化 → **已修 #1446**
- `backend/src/routes/collection_task.rs:27-36`（催收写端点）、`environmental_tax.rs:13-21` 前端零调用

### 排除项（避免误报）
- 生产代码无 `todo!()`/`unimplemented!()` 实际调用
- `textile_safety` 28 端点零调用为误报（前端用自建 axios 实例，`request.*` 扫描器看不见）
- 迁移 down 的显式 no-op 为设计性行为，非半成品

### D. 第三维扫描补充（数据库/功能域半成品）

**后端整模块前端零调用（确认）**
- `backend/src/routes/customer_portal.rs`：10 个路由，前端 API 目录零匹配（客户门户整模块未接线）
  → **已接线 #1449**（Web 端 `/portal` 独立路由树 + 7 页 + 守卫准入 + `e2e/flow/655`）
- `backend/src/routes/finance_alert.rs`：5 个路由，前端零调用（财务告警整模块未接线）
  → **已接线 #1445(API) + #1448(UI)**（`/finance` 第三个业务 tab + `e2e/flow/654`）
- `collection_task`/`environmental_tax`/`contract_signature`：各有 1 处前端引用，需核实是否为完整接线（非整模块缺失）
  → 已核实完成，非缺口（见修复任务规划 T-23/T-24/T-25）

## 待用户裁定的修复项（2026-12-10 批次 5 调查产出）

这四项已完成取证，**结论是"动之前必须有口径裁定"**，不作为可直接开工的待办：

| 项 | 取证结论 | 待裁内容 |
|----|---------|---------|
| T-08 交货周期测算 | 现算法是 `estimate_production_days`（`purchase_delivery_calculator.rs:145-169`）按订购量硬分档（>1000→5 / >500→3 / >100→2 / 其余1，多行取 max×1.2）；`OrderItemInfo.product_id` 完全未用。数据源齐备：`purchase_orders.order_date`/`actual_delivery_date`（后者由 `purchase_receipt_private.rs:172-219` 收货回写），另有 `product_supplier_mappings.lead_time` 人工列 | 用供应商×物料历史均值、用录入 lead_time、还是保留分档为设计口径。**注意**：`e2e/enhanced/513-*.spec.ts:44,56-72` 逐值锁死 `avg_lead_time_days=7`、10件→1、60/501→3、建议到货日，且 `backend/tests/contract_wave4_purchase_delivery_status_test.rs:299-314` 用源码扫描锁住该 SQL 形态——改口径必须同步改这两处断言，属改客户可见交期建议算法 |
| T-09 库存周转平均库存 | `ai/rec.rs:439` 确实用当前库存快照充当平均库存，但 `get_inventory_turnover`/`build_turnover_results` **全仓零调用方**，`ai/mod.rs:82` 的结果结构体挂 `#[allow(dead_code, reason="预留…待接入")]`；前端展示的 `turnover_rate` 来自另一实现（`dashboard_service.rs:1014` 裸 SQL）。可用数据源存在：`inventory_transactions.quantity_before_meters/after_meters + created_at`，且 `services/report/ds.rs:1239-1339` 已有期初期末均值口径可参照 | 删除死代码（符合"占位模块应删"先例）、还是按 ds.rs 口径重算并接入（顺带统一 rec.rs 用中文流水类型串 vs ds.rs 用 `SALES_DELIVERY` 的词表不一致）。仅"改算法不接入"= 空转，不建议 |
| T-11 回滚后健康检查 | 同进程内**不可实现**：`system_update_handler.rs:612` 的 `maybe_schedule_restart` 之后 `process::exit(0)`(:201)，回滚成功即自退；`apply.rs` 内部回滚时进程仍是旧代码。现成探活已在 CLI 独立进程侧（`cli/util/upgrade.rs:216-228` 15 次重试、`:714-730 start_and_health_check`）。健康端点本身齐备：`handlers/health_handler.rs:82/320/350` + 路由 `routes/mod.rs:586-595` + 白名单 `middleware/public_routes.rs:13-20`。既有测试全是权限面，无一条断言回滚后探活 | 探活放部署后置门禁（复用 CLI）、还是只补 handler 返回契约 + 前端"需重启后人工确认"提示、还是做启动期自报健康。服务内新造 HTTP 自探属重复建设 |
| T-12 细码单总重量 | `codex_sheet.rs:297` 注释称"本切片无数据源留空"，但并非本质无解：`sales_delivery_item` 只有 `quantity`(米) 无重量列；可经 `stock_id` 取 `inventory_stock.quantity_kg`（实测），或用 `product.width × gram_weight × 米数` 经 `utils/dual_unit_converter.rs:10-29 meters_to_kg` 折算。**硬约束**：`piece_domain_service.rs:502` 明令不得拿标称克重/幅宽兜底实测重量，且 `product.width`/`gram_weight` 均为 `Option`。另注意打印正文英文键名与字典序是 E2E 锁契约（`e2e/flow/497-color-card-print-docx-face.spec.ts:14-15,49-58,268-277`），可动的只有中文版式文案与取值注入 | 定"取不到实测重量时留空还是点名报错"，再决定接哪条路径；不得填 0 造数 |

**已在不需裁定的前提下落地的两项**：细码单抬头电话改取公司档案（#1450），
`advanced/index.vue` 三个伪懒加载器摘除（#1450，T-19 原判定"补一行调用即可"经查不成立，
已改记为设计形态）。

**E2E 显式 skip（合理环境限制，非缺陷，但需部署环境人工验证）**
- `frontend/e2e/flow/41-system-update-contract.spec.ts:188`：`/system-update/check` release_notes 内容核验 —— 依赖 api.github.com 外网，CI 不可测
- `:197`：更新下载多镜像 + SHA-256/MD5 强校验 —— 依赖真实 release 资产下载（会替换二进制，高危）
- `:203`：摄像头扫码（getUserMedia）—— 需 HTTPS + 真实摄像头 + 用户授权

**说明**：上述 3 个 skip 均有中文原因说明 + `expect(true).toBe(false)` 占位防误删，符合"不写假断言"红线，不计入半成品缺陷；但属于"功能已实现但 CI 未覆盖"，建议在部署环境人工验证清单中登记。
