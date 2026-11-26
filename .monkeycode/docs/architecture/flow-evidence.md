# 流程证据索引（flow-visualizer）

配套 `flow-order-to-cash.dot` 与 `lifecycle-states.dot`。生成日期 2026-11-26。
本文件把图中每条实线边对应到动作路径证据；虚线/红虚线边对应的位置在 `flow-risks-and-gaps.md`。

## 触发点与结果

| 项 | 事实 | 证据 |
| --- | --- | --- |
| 触发 | 前端表单提交到 `/api/v1/erp/sales` | `frontend/src/api/request.ts:125`、`frontend/src/views/sales/` |
| 结果 | `sales_orders.status` 从 draft 走到 completed/cancelled，金额列守恒 | `models/sales_order.rs:20-27` |
| 横切 | 每步都要过权限→RLS→幂等→审计→信封 | `bootstrap/middleware_bootstrap.rs:75-148` |

## 已证实的动作路径（实线边）

| 边 | 证据 |
| --- | --- |
| 建单落库（主表 + 明细 + 取号同事务） | `services/so/order_crud.rs:103,510,735` 三处 `begin()` |
| 取号并发安全 | `utils/number_generator.rs:11,41-54`（格式）、`:257-270`（`pg_advisory_xact_lock`）、`:295-370`（`max+1` 起探测，非 count+1）、`:150-249`（23505 保存点重试 ≤5） |
| 提交 / 审批 / 驳回 / 取消 / 发货 | `services/so/order_workflow.rs:43,127`，补偿事务 `:335` |
| 初始态与禁改态 | `status/sales.rs:14-65`（`CREATE_INITIAL=draft`、`EDIT_OUT_EDGES=[]`） |
| 出库单结构 | `sales_delivery` FK `order_id/customer_id/warehouse_id` → `migration/src/domain/business/m0011_add_sales_and_logistics_extensions.rs:58-60,82-83` |
| 应收对账结构 | `ar_reconciliation_items.reconciliation_id → ar_reconciliations` FK → `…/m0012_add_ap_ar_finance_analysis.rs:312` |
| 销售↔采购溯源 | `purchase_orders.source_sales_order_id → sales_orders.id` 真实 FK → `migration/src/lib.rs:95-99` |
| 出参金额脱敏 | `services/amount_visibility.rs:1-54,143`（四类资源，非 admin 移除金额列） |
| 状态变更推送 | `websocket/notifications.rs`(697 行) + `service_bootstrap.rs:144-154`（Redis Pub/Sub 多实例） + `deploy/nginx.conf:56-66`（Upgrade 透传） |
| 审计只追加 | `migration/src/domain/audit_append_only_guard/m0136_guard_audit_logs_append_only.rs` |

## 事务边界事实

- 统一 `(*self.db).begin()` 取 `DatabaseTransaction`；`.transaction(` 闭包式在 services 内命中 **0**，`.begin()` 命中 **131 个文件**。
- SeaORM 对已开事务再 `begin()` 发 **SAVEPOINT**，所以取号 + INSERT 能在同一逻辑事务内重试（`number_generator.rs:150-249`）。
- 事务开启点分散在 131 个文件，没有集中式事务管理器 ⇒ 跨服务调用的事务传播依赖调用方把 `txn` 传下去，属架构约束而非机制保证。

## 状态词表与流转证据强度

| 单据 | 词表 | 流转动作路径 | 图内线型 |
| --- | --- | --- | --- |
| sales_order | high（`sales.rs:14-65`） | high（`order_workflow.rs:43,127`） | 实线 |
| sales_return | high（`sales.rs:85-110`） | medium（`sales_return_service.rs` 1705 行存在，逐边未核） | 实线 + 点线 |
| purchase_order | high（`purchase_inventory.rs:13-31`） | medium（`services/po/` 目录，逐边未核） | 实线 + 点线 |
| inventory_reservation | high | medium（现货锁缸口径已拍板，落地待回读） | 灰虚线 |
| flow_card | high（含大写镜像态） | low（双轨写入方未定位） | 点线为主 |
| dye_batch | high（16 态） | medium（DB 规则表驱动，规则内容未展开） | 点线为主 |
| custom_order | high（11 态） | medium（`utils/process_state_machine.rs:13-54` 纯函数） | 实线链 + 点线 |
| voucher / accounting_period / ar 对账 | high | low（本轮未定位动作文件） | 点线 |
| inventory_count | high（**无 in_progress**） | low | 点线 |

## 校验方式

- 三张 DOT 通过零依赖静态校验（括号配平 + 悬空边端点 + 空 label），判定器自带变异夹具自证：`node F:/tmp/dotcheck.cjs --selftest` 三项全 OK。
- 未执行 graphviz 渲染（本机无 `dot`）；布局正确性需在 Qoder 的 DOT 格式查看器或 `dot -Tsvg` 环境复核。
- 未执行任何本地编译或 E2E（仓库约束）；行为类结论的证据均为源码静态读证，运行时确认依赖 CI。
