# 流程缺口与失败路径（flow-visualizer）

配套 `flow-order-to-cash.dot`、`lifecycle-states.dot`、`flow-evidence.md`。生成日期 2026-11-26。
本文件只列**图中没有画成实线的部分**：未证实的步骤、缺证据的流转、归属不明项，以及各自的验证动作。

## 场景关键缺口（先看这四条）

1. **收款回填路径不存在**　销售订单有 `paid_amount` / `balance_amount` 两列（`models/sales_order.rs:26-27`），但本轮**未找到把客户付款写回这两列的动作路径**：`/webhooks` 端点全部属于 analytics 域，支付回调腿未证实。图里这段画成红虚线 Unknown 是刻意的——不得据列存在就认为"收款已落库"。
   验证：确认是否只靠 `ar_payment` 手工登记；若要走通道回调，属待产品授权的功能补齐，不是补测。
2. **RLS 策略 fail-open**　`middleware/rls_context.rs:13-16,21`：GUC 未设时策略**放行**，仅靠应用层 `apply_data_scope` 兜底，而带 `department_id` 的实体只有 **13 个**。这意味着"行级隔离"是**纵深防御中的一层薄纱**，不是数据库强制边界。
   验证：枚举有 RLS 策略的表清单，与 13 个实体对齐；确认后台任务（无请求上下文、因此无 GUC）跑业务查询时读到的范围是什么。
   说明：这是**单企业内部的数据范围问题**，与多租户无关——项目已明确删除且不恢复租户隔离。
3. **flow_card 状态大小写双轨**　`status/production.rs:71-102` 同时定义小写九态与 `PENDING/SCHEDULED/COMPLETED/SHIPPED/TERMINATED` 大写镜像态。两套值谁写、谁读、是否等价未定位。比较点或门控值一旦写错一侧，判定**恒 false 且不报错**。
   验证：grep 两套常量的引用点，确认是否存在同义异写；若有，收敛到写入方词表。
4. **软删除谓词与实体不一致**　取号与部分唯一索引假定 `is_deleted=false`（`number_generator.rs:18-20,295-370`、`migration/src/lib.rs:149-155` 的 4 表部分唯一索引），但 `sales_orders` 实体**不含** `is_deleted` 列（全库仅 34 个实体有，且无 `deleted_at`）。按表口径未统一。
   验证：逐表确认哪些单据走软删、哪些是硬删/状态化作废，再校验取号基数逻辑对硬删表是否会跳号。

## 步骤级缺口

| 图中步骤 | 缺什么 | 影响 | 验证动作 |
| --- | --- | --- | --- |
| 锁缸（现货提交时锁） | 口径已拍板（仅 stock 明细、同事务 FIFO、不足整单拒绝、改量差量同步、作废释放），落地范围未回读主干 | 可能超卖或缸号占用不释放 | 读 `services/so/order_workflow.rs` 与预留服务确认锁点与释放点成对 |
| sales_return → COMPLETED | 红字对冲的动作路径本轮未定位 | 退货完成但金额未轧差 | 读 `sales_return_service.rs`(1705 行) 的对冲分支与既有 e2e 断言 |
| purchase_order `SUBMITTED` vs `PENDING_APPROVAL` | 同文件两个近义态并存，是否同义未证 | 审批门控可能漏判 | grep 两常量的写入点与判定分支 |
| `inventory_count` | 词表只有 `pending/in_review/completed`，**没有 in_progress** | 任何按 `in_progress` 写的门控恒 false | 检查前端与 CI 断言有无误用 |
| voucher 过账（posted） | 词表已证，动作文件未定位 | 过账链路无静态证据 | 读 `services/voucher_ops/` |
| 事件出站 | Kafka 有依赖、有 `KAFKA_*` 配置面、有 `event_kafka.rs`，但启动装配未见 producer；同时存在 DB 侧 outbox/死信/幂等表 | 可能"配置存在但从不发消息" | 确认实际出站形态是 Kafka 还是 outbox worker（`wechat_mp_notification_outbox` 同型） |
| 单据号 lock key | 用 `DefaultHasher`(SipHash)，代码自陈跨进程/跨版本可能漂移（`number_generator.rs:630-648`），最终靠 DB UNIQUE + 重试兜底 | 主备切换或滚动升级后锁串行化失效，退化为重试 | 确认回滚重试上限 5 在并发峰值下足够；或改用前缀字符串作 advisory key |

## 失败路径（图中未展开的分支）

- **补偿事务**：`order_workflow.rs:335` 存在 `compensating_txn`，说明审批/流转失败时走补偿而非单事务回滚；补偿失败的次生路径未见证据。
- **熔断与限流**：`middleware/circuit_breaker.rs`（5s 窗口失败率 >50% open、30s half-open）、限流 180 req/min（`middleware_bootstrap.rs:277-284`）。限流命中后前端表现为 429，重试策略在 `request.ts:275-286`（幂等方法 ≤3 次退避）。
- **死信与重放**：`event_dead_letter` 与 `processed_event` 表存在；历史审计经验（is_err 批次）已定"不接死信"的父支裁定，需回读当前实现是否一致。
- **主备切换**：`arc-swap` 原子替换 DB 连接 + `failover_event` 表 + 备库故障切换监视器（`service_bootstrap.rs:113-114,127`）；切换瞬间进行中的业务事务行为未测。
- **Redis 缺席降级**：`redis_cache.rs:40-54` 未配置即 no-op ⇒ 多实例场景下权限缓存失效与 WS 广播静默退化，属"失败不报错"形态。

## 回归路径（改动此链路时必须跑的门）

- 静态：`check-api-envelope.mjs`、`check-api-paths.mjs`、`check-contract.mjs`、`check-i18n.mjs`（状态 labelKey 完整性）、`route-snapshot.mjs --check`。
- E2E：`frontend/e2e/sales/`、`frontend/e2e/fullflow/` 分域用例（全仓 470 个 spec），配对门 `e2e-pairing.yml`（棘轮基线）与真实性门 `e2e-authenticity-guard`。
- 覆盖缺口台账：`.monkeycode/docs/archives/2026-11/e2e-gap/e2e-coverage-gap-2026-11-10.md`、`e2e-uncovered-backlog-2026-11-02.md`——本链路哪些环节尚无 e2e，以该台账为准，不据本文件推断。
