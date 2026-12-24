# 质量属性场景（stimulus → response → measure）

配套 `architecture-review.md`。每条都是**可判定的场景**，不是形容词。
标注：`已支持` / `部分支持` / `未证实`，以及取证到即可判绿的验证方式。

## 数据正确性（最优先）

**QA-1 状态流转不被静默绕过**
- 刺激：前端 PUT 一个手写的 `status` 值，或传一个词表外的 token。
- 期望响应：后端拒绝或忽略该字段，状态只经 workflow 动作变更。
- 证据：`status/sales.rs:14-65` 的 `EDIT_OUT_EDGES=[]`；前端 `normalizeSalesOrderStatus()`（`utils/sales-status.ts:74`）对未知 token **抛错**。
- 判定：**部分支持** —— 机制只覆盖 sales/purchase 两域，其余 12 个词表文件（bpm_crm_contract 50 常量、quality_dyeing 108、textile_safety 121、wage_energy_chemical_business 103、contract_template 57 等）无归一化与抛错。
- 验证：对每个词表文件补 normalize 抛错 + 一条 CI 静态锁（禁止字面量状态比较）。

**QA-2 单据号并发不重号**
- 刺激：同前缀同日高并发建单，含软删行存在的情况。
- 期望响应：号不重复，允许跳号。
- 证据：三层设计——`pg_advisory_xact_lock`（`number_generator.rs:257-270`）、基数用 `max+1` 起探测而非 `count+1`（`:295-370`，软删行仍占号段）、DB UNIQUE + 23505 保存点重试 ≤5（`:150-249`）。
- 判定：**已支持**，且作者自陈局限（SipHash lock key 跨进程可能漂移，`:630-648`）。
- 风险残留：主备切换后（`arc-swap` 换连接）advisory lock 命名空间是否延续——**未证实**。

**QA-3 金额守恒与红字对冲**
- 刺激：退货完成、对账差异、部分付款。
- 证据：`sales_orders` 七列 Decimal（`models/sales_order.rs:21-27`）；历史 e2e 已验"来源金额守恒与红字对冲"（主干提交 ba130644e）。
- 判定：**部分支持** —— 结构已证，`sales_return → COMPLETED` 是否联动对冲本轮未定位动作路径（见 `flow-risks-and-gaps.md`）。

## 权限与数据范围正确性

**QA-4 越权访问被拒并留痕**
- 刺激：无权限角色调用业务端点。
- 期望响应：403 + 审计落库（`resource_type=permission_denied`，键格式 `{resource}:{action}[:{id}]`）。
- 证据：`permission.rs:125-127`（未知资源 fail-closed）、`:154-208`（拒绝审计）。
- 判定：**已支持**。

**QA-5 同企业内部门隔离**
- 刺激：DEPT 档用户查询非本部门单据；或后台调度任务（无请求上下文）执行同一查询。
- 期望响应：只返回授权范围数据。
- 证据：`rls_context.rs:13-16,21` 策略 **fail-open**（GUC 未设时放行），应用层 `apply_data_scope` 兜底；带 `department_id` 的实体仅 13 个；数据范围四档 `data_permission_service.rs:19-31`。
- 判定：**部分支持，且是纵深而非强制** —— 无 DB 层强制保障，正确性依赖每个 service 自己加过滤。
- 验证：枚举 `CREATE POLICY` 表集合 ∩ 13 实体；对 8 个 Scheduler 的查询逐个核 scope。

**QA-6 字段级脱敏**
- 刺激：非 admin 读销售/采购订单列表与详情。
- 证据：`services/amount_visibility.rs:1-54,143`（四类资源出参移除金额列）、`utils/data_permission.rs:71-80`（默认隐藏银行账号/税号/电话/邮箱）、`pii_reveal_audit.rs:16-31`（显形留审计）。
- 判定：**已支持**（属"出参移除"，非库内密文——口令是唯一单向哈希，无加密列）。

## 可回归性

**QA-7 契约变更能被静态门拦住**
- 刺激：后端改响应键名 / 改路由首段 / 加缺 i18n 键。
- 证据：`check-api-envelope.mjs`、`check-contract.mjs`、`check-api-paths.mjs`、`check-route-mount.mjs`、`route-snapshot.mjs --check`（逐字节）、`check-i18n.mjs`；`mp-endpoint-check.cjs` 属小程序域门禁，已随小程序 2026-12-24 下线而失效。
- 判定：**已支持**，覆盖度高于一般同类仓库。
- 缺口：**无门管"前缀写法是否走常量"**（F4 的 179 处硬编码在小程序侧，该域已下线、此项作废）、**无门管"迁移是否注册"**（F6）、**无门管层级环**（F5）。

**QA-8 测试不被改成绿**
- 证据：`e2e-authenticity-guard`（禁 mock/route 拦截，要求真后端真 PG）、`e2e-pairing.yml` 棘轮基线、项目规则"源码错改源码，测试错改测试"。
- 判定：**已支持**（机制层有对抗门，非仅口头）。

**QA-9 覆盖率能被作为门禁**
- 刺激：新代码无测试。
- 证据：`codecov.yml:8-46` target 60 / backend-services 80 / patch 80，但**全部 `informational=true`**；分支 ruleset 零必需状态检查。
- 判定：**未支持为门禁**——只报告不阻塞。这是**有意的现状**，评审只记录事实，不假定应当改。

## 可演进性

**QA-10 单测一个 service 不需要起 HTTP**
- 证据：`services→container=22`、`services→middleware=12`、`services→handlers=3`；`cache_backend.rs:30-45` 已有 trait 抽象 + Mock/DashMap 实现（说明**该方向做过设计**）。
- 判定：**部分支持** —— 抽象存在，但仍有 37 处反向 import 把 HTTP/装配上下文拉进领域层。

**QA-11 换掉 Elasticsearch / 去掉 Kafka 不影响业务代码**
- 证据：`search/elastic.rs` reqwest 裸 HTTP + `routes/mod.rs:436-443` 独立挂载；Kafka 走 `services/event_kafka.rs` 独立模块。
- 判定：**已支持**（可选依赖以模块隔离，非侵入式）。

## 可运维性 / 可观测性

**QA-12 一个请求可端到端追踪**
- 证据：W3C traceparent 解析回写（`observability/trace_context.rs:54,114-119,164-167`）、中间件回写 `X-Trace-Id` 含 panic 路径（`middleware/trace_context.rs:4-22`）、`AppError` 带 trace_id。
- 判定：**已支持**（刻意不引 OTel SDK，`telemetry.rs:19-20` 默认不导出）。

**QA-13 指标真的被抓到**
- 证据：`/metrics` 自建（`prometheus 0.13`，`routes/mod.rs:493-506`）；但 `monitoring/prometheus.yml:32-37` 抓 `localhost:8080`，后端默认 **8082**（`config.yaml.example:14-16`）。
- 判定：**未证实/存在冲突** —— 除非部署时显式改端口，否则 bingxi-backend job 恒无数据。这是 F14。

**QA-14 主备切换可控**
- 证据：`arc-swap` 原子替换连接（`Cargo.toml:100` 注释、`database/mod.rs:6-19`）、`failover_event` 表、备库故障切换监视器（`service_bootstrap.rs:113-114,127`）、`admin/failover` 端点（`routes/mod.rs:524`）、Grafana failover 看板。
- 判定：**机制已实现，行为未验证**（无切换演练证据）。

**QA-15 部署可回滚**
- 证据：`deploy/deploy.sh:14-26,39-46` 预检端口冲突、`快速部署/install.sh` 支持 update/start/stop/status；真实上线记录含备份与替换（`deploy-report-2026-06-21.md:1-27`）。
- 判定：**部分支持** —— 备份有记录，但**回滚脚本/SLA 未见**；无容器化 ⇒ 回滚＝二进制替换。
