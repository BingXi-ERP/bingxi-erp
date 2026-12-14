# 性能与规模现状基线（2026-12-13 实测）

> 基线来源：本地 `git ls-files` / `find` 实测 + CI `ci-perf-bench` 制品（`perf-bench-report`）+
> 99 并发代码级取证（`clippy-by-lint-id` 与源码）。本文是**活文档**，每次优化落地后更新对比值。
>
> 目标口径澄清：「99 并发快 1000 倍」不是单一改动可达的常数量纲。可度量的工程目标是：
> 99 并发下 P95 从秒级排队压到亚百毫秒；每项优化必须有前后数据，不以"感觉更快"验收。

## 一、代码规模基线（本仓库工作树，2026-12-13）

| 维度 | 实测值 |
|------|--------|
| 后端 `.rs` 文件（backend/src） | 1185 |
| 后端 src 行数 | 335,158 |
| 后端测试文件（backend/tests） | 585 |
| 前端 `.ts` + `.vue` 文件（frontend/src） | 762 |
| 前端行数 | 224,649 |
| E2E spec（frontend/e2e） | 661 |
| 迁移文件（`m0*.rs`） | 145 |
| CI 关键门禁 job 数 | 88（86 success + 2 固定 skip 为发版门） |

## 二、CI 性能基准基线（`ci-perf-bench`，2026-12-13T03:23:44Z）

四项 criterion 基准**全部为首次基线采集**（无历史回归可比），均为**单线程纯函数微基准**：

| 基准 | 代表耗时（中位） | 性质 |
|------|----------------|------|
| `inventory_calculation_bench` | 84.6 ns / 3.82 ns / 86.8 µs | 单线程纯计算 |
| `voucher_generation_bench` | 6.52 ns / 6.56 µs | 单线程纯计算 |
| `dye_cost_collection_bench` | 46.1 ns / 1.28 µs / 135 µs | 单线程纯计算 |
| `wage_calculation_bench` | 14.6 ns / 44.8 ns / 75.5 µs | 单线程纯计算 |

**度量缺口**：这些基准无 DB、无 HTTP、无并发，不能回答「99 并发下快多少」。
任何优化若只让这些纳秒数字变小，不构成业务性能改善证据。

## 三、99 并发真实瓶颈（代码级取证，按影响排序）

| # | 瓶颈 | 证据位置 | 优化方向 / 状态 |
|---|------|----------|-----------------|
| 1 | 单号生成 `pg_advisory_xact_lock(前缀+日期)` + `LIKE 'prefix%'` 当日全扫；锁持有到最外层事务提交 | `utils/number_generator.rs:427-560` | 已有 `system_number_sequences` 原子计数路径；去 advisory lock 需同时处理历史号段/占用探测/23505 保存点重试，**列专项**，不在本批盲改 |
| 2 | RLS 钩子每次借连接多一轮 SQL；无上下文时 RESET 两条独立语句（PG prepared statement 限制，不可合并） | `middleware/rls_context.rs:103-211` | 上下文场景已合并为单条多 `set_config`；RESET 保持独立；剩余优化（连接级值缓存跳过）属安全边界，需单独评审 |
| 3 | 审计全量缓冲请求/响应体（64MB 上限）仅为截断 5000 字符；两套审计入口单消费者串行 insert | `middleware/omni_audit.rs:262-354`、`services/omni_audit_service.rs:129` | 全量留痕与 PII 脱敏是合规要求（功能不变约束下不改为元数据审计）；批量 insert 牵涉签名/告警/死信补偿，列专项 |
| 4 | 6 处缓存无 single-flight：TTL 到期瞬间同角色 99 请求全部 miss，99 条等价 SQL 进池 | `middleware/permission.rs:703`、`middleware/auth.rs:63-87`、`services/dashboard_service.rs:27` | 可用 moka `try_get_with` / per-key OnceCell 合并，待办 |
| 5 | 每请求固定 auth/permission 往返 2-4 次；JTI 走 Redis 全局 Mutex 串行 | `middleware/auth.rs:225,314,365`、`services/auth_service_ops/jti.rs` | 认证快照合并查询 + Redis 连接池化，待办 |
| 6 | 限流/熔断单 `std::sync::Mutex<HashMap>` 全局临界区 | `middleware/rate_limit.rs:20`、`circuit_breaker.rs:264` | 临界区短但 99 并发成单点；分桶或原子状态，待办 |
| 7 | release 未开 LTO、sqlx 日志 Debug 每条 SQL 一次 tracing 事件 | `backend/Cargo.toml:[profile.release]`、`bootstrap/infra_bootstrap.rs:110` | 已在 perf/build-profile PR 处理（thin LTO + SQLX_LOG_LEVEL 默认 Warn） |

## 四、已完成的优化（前后对照口径）

- AI 分析域：`inventory_transaction` / `sales_order_item` 整行实体全量内存聚合 → SQL `GROUP BY` / 窗口函数下推（12 处）
- 报表域：`report/ds.rs` 库存聚合与库存周转四组数据下推 SQL、vouchers 来源复合索引
- 热路径 N+1：色卡发放汇总、供应商异常检测、预算考核/预警 → 批量 IN / 单次聚合
- 首屏：`Dashboard.vue` 两路请求 `Promise.all` 并行
- 构建/日志：thin LTO、sqlx 日志降噪、删除零引用死模块
- 不变量回归：`property_invariants_test.rs`（RBAC/换算/信封/Decimal/资源段）+ `property_state_machine_test.rs`（8×8 / 10×10 穷举）

## 五、下一批验收清单（每项必须带数据）

1. 单号生成：991 并发建单 P95 前后对比；`pg_locks` 等待采样；单号唯一性属性测试
2. 缓存 single-flight：TTL 到期瞬间同角色 99 并发，统计回源 SQL 次数从 ~99 降到 1
3. 认证快照合并：每请求 auth 相关 SQL 往返次数前后对比
4. 并发基准资产：把 `criterion` 并发模式（99 任务）+ k6/oha SLO 纳入 CI，否则前 3 项无法证明
5. 死代码：clippy `dead_code` 基线从 136 条逐步下降，带 allow 标注的预留入口单列不删

## 六、回滚方案

- 所有优化分支均从 `origin/main` 独立建立，单分支单 PR；回滚 = revert 该 PR 的 squash commit
- 数据库迁移（vouchers 索引）`down` 精确 DROP，不影响数据
- `SQLX_LOG_LEVEL=debug` 可即时恢复旧日志行为；LTO 回滚只需还原 Cargo.toml profile
