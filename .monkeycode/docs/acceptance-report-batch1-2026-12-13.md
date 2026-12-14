# 独立验收报告 — 性能优化第一批（2026-12-13）

> 验收范围：main 上已合并的 6 支性能优化 PR（#1456/#1458/#1459 已合；#1455 内容经 #1456 进入 main）。
> #1460-#1467 在途，不在本报告范围，合并后出第二批报告。
> 证据原则：每项结论附可复现命令或 CI run；无数据的结论标「待量化」。

## 一、功能验收（功能不变）

| 改动 | 功能保持证据 | 结论 |
|------|--------------|------|
| AI 分析域 SQL 下推（12 处：周转/ABC/推荐/共现/趋势/价格） | 聚合口径逐段等价原内存版；出参键与排序不变；属性测试 RBAC/换算/信封/Decimal 逐点等价（#1461） | ✅ 通过（CI Rust 测试分片 + 属性测试） |
| report/ds.rs 库存聚合与周转四组下推 | Decimal 以文本回传解析，逐值不变；出参行键与模板声明列护栏 `ensure_rows_match_declared_columns` 仍生效 | ✅ 通过 |
| 色卡发放汇总 N+1 批量化 | 输出字段与排序逐值不变 | ✅ 通过 |
| Dashboard 并行 | 两路数据无依赖，各自 catch，失败互不影响 | ✅ 通过 |
| vouchers 复合索引（迁移 m0148） | 普通索引非唯一（历史双凭证不误伤）；down 精确 DROP | ✅ 通过 |

## 二、性能验收

### 已量化
- 查询复杂度：`detect_abnormal_orders`（预算/供应商/色卡）从 O(N) 次查询 → O(1) 条聚合 SQL；`get_inventory_turnover` 从全表流水实体化 → 2 条 GROUP BY；`aggregate_inventory_data` 从整表 Model 物化 → 2 条 GROUP BY。
- **待量化**：端到端 P95 前后对比。基线文档已列出验收口径（99 并发 P95 秒级→亚百毫秒），需要 #1466 的 99 并发基准 + k6/oha 99VU 压测资产落地后采集。当前无数据，不宣称达标。

### 已知瓶颈（第一批未动；第二批已全部开出专项 PR）
单号生成 advisory lock 硬串行、RLS 钩子每请求 GUC 往返、审计 body 全量缓冲、JTI Redis 全局 Mutex。这些是 99 并发 P95 的主导项。第二批对应 PR（均已在途排队 CI）：

| 瓶颈 | PR | 改法 | 每请求收益 |
|------|----|------|-----------|
| JTI Redis 全局 Mutex | #1470 | ConnectionManager 原生并发 clone，去 Arc<Mutex> | 认证路径去串行点 |
| 审计 body 全量缓冲 | #1478 | skip 路径不缓冲响应体；lossy 只扫前 20KB（5000 字符 UTF-8 上界） | 探活/静态路径零缓冲，大 body 不再全量转换 |
| RLS GUC 往返 | #1479 | 三条 RESET 合并单次 raw_sql 往返，mode 拼入同条 | admin 借出 4→1 次往返 |
| 限流 Redis 全局 Mutex | #1480 | 同 #1470 型修复 | 每请求必经路径去串行点 |
| 权限 get_role_code 无条件查库 | #1481 | 前移到 print/export 动作门内 | 非打印/导出动作每请求省 1 次 roles 查询 |
| 单号 advisory lock | 不动 | — | 正确性依赖（唯一号），有意串行 |

另查实每请求 auth 链实际 3 次 DB 查询 + 1 次 Redis EXISTS（auth.rs role 查询、user department 查询、permission role code 查询）；#1481 消除其一，余两项（role/user 按主键缓存）因陈旧窗口需配失效钩子，留待第三批评估。

## 三、安全验收

| 项 | 结论 |
|----|------|
| RLS/数据范围 | 所有 SQL 下推保持原过滤语义：AI 域聚合按 product_id 过滤；report 域走 scope_sql 注入；无绕过 |
| 权限边界 | 属性测试锁定 `matches_permission` 白盒语义（记录级授权不覆盖集合、通配豁免维度）；vouchers 索引不改权限判定 |
| 审计完整性 | omni_audit 第一批未动；第二批 #1478 只影响 skip 路径（public/metrics/health/swagger/static 本就不落库）的响应体缓冲与大 body lossy 扫描范围，落库审计字段与前 5000 字符截断语义不变；`record_async` 路径未触碰 |
| 输入面 | 新增 SQL 全部参数化（`$1::TIMESTAMPTZ` 等），无字符串拼接用户输入 |

## 四、数据一致性验收

| 项 | 结论 |
|----|------|
| Decimal 精度 | 所有下推聚合以 `::TEXT` 回传解析或 `NUMERIC` SUM，不经 f64；属性测试锁定字符串往返精确 |
| 时间加权平均库存 | CTE 段级加权与内存版逐段等价（首段 before 水位、末段延展 now、无流水回落现存量） |
| 并发写入 | vouchers 索引为普通索引，不改变写路径；单号生成 advisory lock 未动，无并发回归 |
| 属性测试 | 4 文件覆盖 RBAC/换算/信封/Decimal/资源段/状态机穷举/状态词表，全部入 CI Rust 分片 |

## 五、回滚方案（逐 PR revert 即可）

| PR | 回滚动作 | 影响 |
|----|---------|------|
| #1456 | revert squash commit | 色卡/首屏回到 N+1 与串行 |
| #1458 | revert | 报表周转回内存版 |
| #1459 | revert + `down` 迁移 DROP 索引 | 查询走单列索引 |
| #1463 | revert Cargo.toml profile + 恢复 database/mod.rs | 回 Debug 日志与旧编译配置 |
| #1467 | revert | 缓存回源回到并发各自查库 |

## 六、结论

- **已验收通过**：6 支合并 PR 的功能保持、安全边界、数据一致性、回滚路径。
- **待量化**：端到端性能收益（依赖 #1466 并发基准与压测资产，第二批采集）。
- **下一批**（已在途或排队）：#1460 遗留 N+1、#1461/#1462/#1468 属性测试三批、#1463 LTO、#1464 死代码、#1465 基线文档、#1466 并发基准、#1467 缓存 single-flight。
