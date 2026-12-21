# 历史 Bug → 属性测试 / 不变量覆盖矩阵

> 目标项：把过去修复的每一个 Bug 转化为属性测试；找出所有隐含不变量并争取证明/反例。
> 本文跟踪转化进度与优先级。属性测试文件位于 `backend/tests/property_*_test.rs`；
> 各 PR 合并后从临时分支进入 main。

## 一、已完成转化（7 批，14 支 PR 中的 7 支）

| Bug 族（历史 commit） | 不变量 | 属性测试 | 覆盖方式 | 状态 |
|---|---|---|---|---|
| 越权放行 / 记录级授权误用整集合（#1419/#1441 族） | `matches_permission == 白盒语义`；记录级授权永不覆盖集合；超级通配只豁免资源/ID 维度 | `property_invariants_test.rs` | 2000 组固定种子枚举 + 逐点等价 | PR #1461 待合并 |
| 半套参数反算假公斤数（数量换算修复族） | 提交值恒优先；缺克重/幅宽恒归零；合法组合非负 | `property_invariants_test.rs` | 500 组/性质 | PR #1461 |
| 分页承载键漂移致列恒空（#1433） | `PaginatedResponse` 序列化恒为四键 `items/total/page/page_size` | `property_invariants_test.rs` | 200 组 | PR #1461 |
| 金额经 f64 中转精度丢失（#1432） | Decimal 序列化恒为字符串且往返精确 | `property_invariants_test.rs` | 300 组 | PR #1461 |
| 动作关键字被当资源 ID（URL 段推导修复族） | 资源段永不为动作 keyword；数字段必提取 ID | `property_invariants_test.rs` | 800 组 | PR #1461 |
| 状态机任意跳转 / 终态复活 / 越级（#1439 TOCTOU、状态词表族） | 销售编辑口 8×8 仅幂等+白名单；定制订单 10×10 终态封闭、取消汇点、正向链唯一 8 步 | `property_state_machine_test.rs` | **穷举证明**（全部状态对，非采样） | PR #1462 |
| 状态词表大小写混用 / 中文词表英文化列恒空（#1405/#1437 族） | 英文闭合词表 ALL 全 valid、大小写变体拒绝；中文词表 ALL 全含 CJK、英文化变体拒绝、常量在 ALL 中 | `property_status_vocab_test.rs` | 全部词表常量扫描 + 变体枚举 | PR #1468 |
| 数据范围读/写门越权（#1419 数据范围批量修复族） | 非 admin 可见行恒满足 dept/self 范围；写≤读严格性；parse_scope fail-closed；旧读门按部门列判定变体 | `property_datascope_test.rs` | 13 用例读门 + 写门 Plan A + 严格性穷举 | PR #1472 |
| 单号基数判据旁路号误当基数 / 合法流水漏解（单据号生成修复族） | `base_seq_from_suffix`：纯数字流水恒解析为原值；短于宽度恒拒绝；非 ASCII 数字/符号/字母混排恒拒绝 | `number_generator.rs` 内联 `#[cfg(test)]` | 4000 组固定种子枚举 | PR #1473 |
| 凭证借贷不平衡 / 全零空壳 / 零分录放行（财务勾稽 #1397 族） | `validate_entry_shape_core`：借贷相等且至少一侧非零必过；借贷不等/全零/零行必拒 | `voucher_ops/crud.rs` 内联 `#[cfg(test)]` | 2000+2000+500 组 | PR #1474 |
| 凭证按来源单幂等（同来源多凭证） | 同一 `(source_type, source_bill_id)` 至多 1 张凭证；非草稿重复审核被状态门拒绝；生成环节同源已存在则跳过不重建 | `property_voucher_idempotency_test.rs` | 真库 3 用例（AP 首审/AP 重放/AR 首审+重复） | 本批（feat/comprehensive-cleanup） |
| 状态机 TOCTOU（6 生产域 begin+lock_exclusive） | 并发读同一行状态时最多一个事务通过状态门 | `property_toctou_concurrency_test.rs`（5 域）+ `property_flow_card_toctou_test.rs`（flow_card） | 真库 N task Barrier 并发断言恰 1 成功，6 域全覆盖 | 既有 |
| 色号并发创建重复（#1440 父行锁串行化） | 同产品同色号并发创建至多 1 行；不同色号并发无假冲突 | `property_product_color_concurrency_test.rs` | 真库 N=8 Barrier 并发，断言恰 1 成功/行数恒 1 + 异色全成功 | 本批（feat/comprehensive-cleanup） |

## 二、待转化（按可测性与价值排序）

| Bug 族 | 建议不变量 | 可测性 | 优先级 |
|---|---|---|---|
| 单号并发重复（编码规则并发创建） | 同一前缀+日期下任意并发序列产生唯一单号；23505 重试后无跳号/重号 | 纯逻辑 suffix 判据已落地（#1473）；真库并发多 task × K 次断言 suffix 集合 == {1..NK}（范式 `number_generator_insert_with_no_retry_test.rs`） | 高 |
| 审批原子性/锁缸/财务勾稽（#1397） | 凭证借贷恒平衡（**已落地 #1474 纯逻辑**）；收货→应付金额守恒（落库，需真库） | 纯计算部分已完成；金额守恒需真库 | 中 |
| 客户数据范围越权（#1419 数据范围批量修复） | 任一非 admin 角色的可见行恒满足 dept/self 范围 | **已落地 #1472**（property_datascope_test.rs 纯逻辑穷举）；RLS 运行时层需真库 | 中 |
| JTI 吊销/旧令牌重放（#1365） | 登出后的 token 恒 401；JTI 不复用 | 需真库/Redis | 中 |
| 导出无文件根因（#1437） | 任意合法导出请求响应为 application/octet-stream 且非空 | 集成测试可测，属性化价值低 | 低 |
| API 前缀漂移（#1414） | 所有前端调用路径恒以 `/api/v1/erp` 起步（已有 check-api-paths 门禁覆盖） | 已有门禁 | 低 |

## 三、方法说明

- **属性测试 vs 逐例测试**：属性在参数空间枚举并断言通用性质，反例携带完整输入；逐例只覆盖单点。
- **确定性伪随机**：`Lcg` 固定种子，同一输入空间每次完整复现，避免 flaky。
- **穷举证明**：状态空间有限（8/10 状态）时遍历全部组合，等价于小场景的形式化证明；比采样更强。
- **零新增依赖**：不引入 proptest/quickcheck，避免 Cargo.lock 变更与 crates.io 风险；确定性枚举同样满足属性测试定义。

## 四、验收口径

- 每个"已完成转化"行必须能在 CI 的 Rust 测试分片中跑通（head 绑定的 run 全绿）。
- "待转化"行在对应属性测试落地并 CI 全绿前保持未完成，不以"已有 E2E 覆盖"替代。
- 新增不变量优先添加到现有 `property_*_test.rs`，不为单一性质新建文件。
