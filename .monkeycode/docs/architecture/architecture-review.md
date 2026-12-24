# 布行 ERP 架构评审（risk-quality-reviewer）

评审日期 2026-11-26　评审对象 `E:\work\bingxi\repo1`（github.com/BingXi-ERP/bingxi-erp）工作树 `main`
配套：`risk-map.dot`（风险关系）、`quality-scenarios.md`（质量属性场景）、`remediation-plan.md`（整改次序）、
`business-readiness-findings.md`（业务应用适配度）、`deployment-topology.dot`（运行形态）
架构基线：`system-model.structurizr.dsl`；依赖事实：`dependency-graph.json`、`contract-path-dependency.json`

> **📌 小程序下线标记（2026-12-24）**：小程序已下线（用户裁定：项目只保留手机端与 Web 端）。本评审中以小程序为受评对象的发现保留为**下线前历史事实**，相关节点与边已在图/DSL 中标 `Offline`，不再作为待整改项。

## 评审目标与风险容忍度

这套系统是一个**纺织面料行业的单企业生产型 ERP**：四端共契约、单库、单进程后端、已真实部署（`deploy/deploy.sh`、`快速部署/install.sh`、`deploy-report-2026-06-21.md` 是一次真实上线记录）。
因此"真正重要的质量属性"排序是：**数据正确性 > 权限与数据范围正确性 > 可回归性（改动不被静默破坏）> 可演进性 > 可用性 > 性能**。
不是 SaaS，所以**不把水平扩展与多租户隔离当目标**（项目已明确删除且不恢复租户隔离）。

## 总体判断

架构是**清醒的模块化单体 + 强证据纪律**，不是失控的上帝单体。三条正面判断：

1. **`models` 层零出边**（实测 50 条层间边中无任何 `models→` 方向）——365 个实体是干净的契约叶子，这是单体能长期演进的前提。
2. **权限判定 fail-closed**：未知资源段直接 403（`middleware/permission.rs:125-127`），拒绝落审计（`:154-208`），不是静默放过。
3. **验证面密度罕见地高**：28 个 CI job + 7 个自研静态门（`frontend/scripts/check-*.mjs`、`route-snapshot.mjs --check`）+ E2E 真实性门与配对棘轮门；测试资产 backend 545 / e2e 470 / 前端单测 62。

风险集中在**"正确性依赖约定而非机制"**这一类：词表大小写、URL 段=权限键、信封旁路、迁移手工注册、RLS fail-open——它们的共同特征是**错了不报错**。

## P1 发现（按影响排序）

### F1　RLS 策略 fail-open，且覆盖面只有 13 个实体
`middleware/rls_context.rs:13-16,21`：GUC 未设时策略**放行**，实际隔离靠应用层 `apply_data_scope` 兜底；带 `department_id` 的实体仅 **13 个**（365 个实体中）。
后果：任何绕过 RLS 中间件的读路径（后台调度任务 `service_bootstrap.rs:870-976` 的 8 个 Scheduler、CLI、初始化服务）没有部门上下文，读到什么取决于 service 是否自己加了 scope 过滤——**没有机制保证**。
影响属性：数据范围正确性、安全。证据强度：high（代码直读）。
⚠ 表述边界：这是**企业内部数据范围**问题，与多租户无关，不得写成"缺租户隔离"。
验证：枚举数据库侧 `CREATE POLICY` 覆盖的表集合，与 13 个实体对齐；确认后台任务的查询是否都带 scope。

### F2　状态词表大小写双轨，门控错值恒 false
实测并存形态：`sales_order` 小写八态 vs `sales_return` 大写五态**同文件**（`status/sales.rs:14-110`）；`purchase_order` 同时有 `PENDING_APPROVAL` 与 `SUBMITTED`（`purchase_inventory.rs:13-31`）；`flow_card` 小写九态**加大写镜像态**（`production.rs:71-102`）；`inventory_count` **没有 in_progress**。
后果：比较点或门控值写错一侧时判定恒 false，**不抛错、不红**，只表现为按钮不可达/状态不流转/筛不到行。
正面证据：前端有 `normalizeSalesOrderStatus()`（`utils/sales-status.ts:74`）对未知 token **抛错**——但只覆盖 sales/purchase 两域，其余 12 个词表文件无对应归一化。
影响属性：数据正确性、可回归性。证据强度：high。

### F3　响应信封有四类旁路，前端已出现"多键试探"
`utils/response.rs` 是权威信封（`ApiResponse{code,data,message,total}` + `PaginatedResponse{items,total,page,page_size}`），但实测旁路：
① `utils/error.rs`（1260 行、11 处 `IntoResponse`）构成第二套错误形状；
② handler 直接 `Json(json!({...}))` 不经信封（`handlers/budget_management_handler.rs:924,938,954,972,1005`）；
③ 二进制/文档流直出（`handlers/supplier_handler.rs:1232`，属设计内）；
④ Setup 模式裸 `Json(InitStatusResponse)`（`bootstrap/routes_bootstrap.rs:50-72`，属设计内）。
前端侧的连带证据：`frontend/src/api/` **0 处**兜底试探，但 `frontend/src/views/` 有 132 个文件含 `?? []` / `|| []`，其中最典型的是 `views/account-subject/tabs/SubjectListTab.vue:312` 的 `d?.items || d?.data || d?.list || []`——**三个候选键同时试探，正是本项目明令禁止的"用兜底掩盖缺键"，且它掩盖的是契约不确定性本身**。
影响属性：数据正确性、可维护性。证据强度：high（旁路 ② 与前端试探都有精确位置）。
说明：`views/advanced/components/SubscriptionPanel.vue:372` 有注释明确"已加载载荷不做 `?? []` 兜底"，说明规则被知晓且部分执行 ⇒ 这是**执行不一致**，不是认知缺失。

### F4　三端契约高度不对称，而权限键由 URL 段推导
实测：后端 301 个资源段，SPA 触达 92、小程序触达 19（下线前实测），**两端共用仅 13**；SPA 独有 79，小程序独有 6。
叠加 `permission.rs:212-223` 的"权限键=f(seg3,seg4)"，端点不对称**直接等于鉴权键不对称**：同一业务能力在两端要求不同权限记录，一处漏配即权限漂移。
已核实一例：`/users/*`（`routes/iam.rs:23-32`，含 `/users/me`）与 `/user/profile`、`/user/avatar`（`routes/mod.rs:247,251`）职责重叠却分属两个鉴权命名空间。
写法失控一例：小程序自有 `BINGXI_PREFIX` 常量（`libs/utils/apiGateway.js:32`）但 **179 处硬编码全前缀**（SPA 仅 11 处）——小程序已于 2026-12-24 下线，本条随之作废。
影响属性：安全、可回归性。证据强度：high（计数与位置均可复演）。

### F5　层级环 24 条，全经 5 个枢纽；`container` 自身成环
`services→container=22`、`services→middleware=12`、`middleware→services=7`、`utils→middleware=4`、`services→handlers=3`、`constants→utils=1`。
`container` 设立动机在 `lib.rs:8-9` 写得很清楚——**打破 utils↔services 环**；现在它自己成了环的枢纽（`fan-in 261`）。
后果：service 层无法脱离 HTTP/装配上下文单测，Rust 侧又**禁止本地编译验证**，于是这类耦合直接把"改一处"的成本推到全量 CI run（历史实测墙钟约 168 分钟）。
影响属性：可测试性、可演进性、交付反馈速度。证据强度：high。

### F6　迁移必须手工注册进链，未注册即被复用库静默跳过
`migration/src/lib.rs:286-379` 是 `Migrator::migrations()` 的人工登记表，注释（`:55-280`）明确"新迁移须置于链尾为独立顶层域，否则复用库被台账整体跳过"，并要求"注册进链、可重放、幂等"（`:117`）。
后果：**建了迁移文件 ≠ 迁移被执行**。在复用库的 CI 车道上，漏注册表现为"列不存在"类红或"恰好没测到"类假绿。134 个 `m0*.rs`、最大 m0141，全靠人记。
影响属性：可回归性、交付可靠性。证据强度：high（约束写在代码注释里，即承认无机制保障）。

### F7　入口层无 TLS、无容器化，HTTPS 需部署方手工补
`deploy/nginx.conf:83-86`：443 块**已从主配置移除**，注释要求另行 include `/etc/nginx/bingxi-ssl.conf`；HSTS 仅在 production 条件注入（`main.rs:71`，实现 `middleware_bootstrap.rs:382-391`）。
全仓**无任何 Dockerfile / 可编排 compose**（`compose.scan-baseline.yml:9` 自陈此事），运行形态是单 Linux 主机 + systemd（`bingxi-backend.service:9-37`）+ 同机 nginx。
后果：按脚本 `curl … | sudo bash -s install` 装完即为**明文 80 端口对外**，除非部署方主动补 SSL 片段。这是安全头的实际生效路径，不是理论问题。
影响属性：安全、可运维性。证据强度：high。

### F8　可选依赖静默降级：Redis 与 Kafka
`utils/redis_cache.rs:40-54`：`REDIS_URL`/`JTI_REDIS_URL` 未配置时全部降级为 no-op。
影响：限流（180 req/min）、JTI 吊销、权限缓存失效、WS 多实例广播**同时失效但都不报错**；多实例部署时表现为"权限改了不生效""通知只在一个实例可见"。
Kafka 侧：依赖、`KAFKA_*` 配置面（`settings.rs:1164-1182`）、`event_kafka.rs` 与 1380 行载荷模块都在，但启动装配未见 producer——**配置面存在而行为未知**（本轮未证，列为待核而非结论）。
影响属性：可靠性、安全。证据强度：high（Redis）／medium（Kafka）。

## P2 发现（择要）

| 编号 | 发现 | 证据 | 属性 |
| --- | --- | --- | --- |
| F9 | 巨型文件集中：`crm_handler.rs` 2262、`event_bus_ops/listener.rs` 1958、`print_handler.rs` 1862、`crm/lead.rs` 1775、`bulk_color_approval_service.rs` 1758、`sales_return_service.rs` 1705 | 行数全量排序 | 可维护性 |
| F10 | `#[allow` 抑制 879 处，其中 `allow(dead_code)` 1162 次出现 | grep 计数（旧报告为 103 处，已漂移） | 可演进性 |
| F11 | 运行时panic面：`.unwrap()` 111 次/36 文件、`.expect(` 78/26、`panic!` 23/8、`unsafe` 1；热点在 `textile_safety_limit_judge.rs:13`、`po/order_ops/crud.rs:12`、`inventory_deduction.rs:10` | 计数与 top6 | 可靠性 |
| F12 | 单据号锁 key 用 `DefaultHasher`(SipHash)，代码自陈跨进程/版本可能漂移（`number_generator.rs:630-648`），最终靠 DB UNIQUE + 重试 ≤5 兜底 | 源码注释 | 数据正确性（已缓解） |
| F13 | 软删口径不统一：`is_deleted` 34 个实体、`deleted_at` 0 个，`sales_orders` 无该列但取号/部分唯一索引假定 `is_deleted=false` 谓词（`migration/src/lib.rs:149-155`） | models grep + 迁移 | 数据正确性 |
| F14 | 观测端口冲突：后端默认 **8082**（`config.yaml.example:14-16`、`frontend/nginx.conf:37`），但 `monitoring/prometheus.yml:32-37` 抓 **localhost:8080** 的 `/metrics`；且 `frontend/nginx.conf`（8080→backend:8082）与 `deploy/nginx.conf`（systemd 同机）两套入口拓扑并存 | 两侧配置对读 | 可观测性 |
| F15 | 覆盖率门全部 informational：`codecov.yml` target 60%、backend-services 80%、patch 80%，`informational=true` **不阻塞合并**；仓库规则也写明"零必需状态检查"（分支 ruleset 无 required checks） | `codecov.yml:8-46` | 可回归性 |
| F16 | 上传件落本机磁盘、无对象存储（无 S3/OSS/minio 依赖），备份与扩容与单盘耦合 | `Cargo.toml` grep、`routes/static.rs` | 可运维性 |
| F17 | 版本号 7 处各自为政：SPA `2026.617.0001`、根 `VERSION` `2026.723.1842`、`Cargo.toml` `2026.810.1`、小程序 `1.0.0`/`1.0.0`/`3.13.10`（小程序已于 2026-12-24 下线，其版本声明随之作废）、Tauri `0.1.0`×2；仅根 `VERSION` 被 `deploy.sh:599` 消费，CI 发版轮 sed 改写 Cargo 版本（`ci-cd.yml:2506-2530`） | 各文件原文 | 交付一致性 |

## 与既有文档的对账（本轮重测）

`TECHNICAL_DEBT_REPORT.md`（未标日期，Clippy baseline 316）与 `PROJECT_HEALTH_REPORT.md`（2026-07-28 更新，主体内容 2026-06）：

| 旧报告结论 | 2026-11 实测 | 判定 |
| --- | --- | --- |
| §8.1 双套迁移体系 | 只有 `backend/migration/` 一个 crate（`backend/migrations`、`backend/src/database/migration` 均不存在；仅 `.monkeycode/docs/database/legacy-migration-snapshots/` 留旧快照） | **已消**，旧结论过期 |
| §4.1 unwrap 191 处 | **111 次 / 36 文件** | 已降 42% |
| §4.2 expect 121 | **78 / 26 文件** | 已降 |
| §4.3 panic! 26 | **23 / 8 文件** | 基本持平 |
| §3.1 unsafe 2 处 | **1 处** | 已降 |
| §5.1 `#[allow(...)]` 103 处 | **`#[allow` 879 处（其中 allow(dead_code) 1162 次出现）** | **大幅上升**——旧报告口径可能只数属性行数；无论口径，抑制量已不可同日，`dead-code-audit.yml`（周一 cron，strip 后统计）是唯一的对抗门 |
| §8.4 TODO/FIXME/HACK 14 | TODO **10**、FIXME **0**、HACK **0** | 已降，注释卫生良好 |
| §8.3 循环依赖"风险" | 实测 **50 条层间边 / 24 条层级环**，枢纽集中在 5 个层 | 由"风险"升级为**已量化事实**（见 F5） |
| `ARCHITECTURE.md` 技术栈与 ER | Axum 0.7→实际 0.8；`uuid` 主键→实际 `i32`；`order_number/user_id`→实际 `order_no/created_by`；models 326→365；`backend/migrations/`→`backend/migration/` | **`ARCHITECTURE.md` 已不可作为改动依据**，逐条见 `system-model.architecture-understanding.md` 对账表 |
| `INTERFACES.md` | gRPC/`@bingxi/sdk`/proto/`AUTH_001` 错误码全不存在（AGENTS.md:11 已定性为设想稿） | 文件仍在仓库且仍具误导性，见整改项 A6 |

## 正面项（应显式承认，避免整改时误伤）

- 中间件洋葱**唯一组装点** + 顺序注释齐备（`middleware_bootstrap.rs:75-78`），且代码里留着"RLS 曾在 auth 外侧导致静默失效"的缺陷记录（`:106-107`）——这是活文档级实践。
- 单据号生成的并发安全是**三层设计**（advisory lock + `max+1` 起探测而非 `count+1` + DB UNIQUE 保存点重试），并把局限写进注释。
- 审计面成体系且有 DB 侧只追加约束（`m0136`），PII 显形有独立审计表（`pii_reveal_audit.rs:16-31`）。
- 前端把状态标签做成"常量数组 + normalize(抛错) + LabelKey + TagType"的可复制范式，`check-i18n` 会校验 labelKey 存在性——**机制化**而非口头约定。
- 后端全库无裸中文字符串泄漏进 `.vue`（实测 0），i18n 只有 zh-CN/en-US 双语且强制齐备。

## 未知与不做的判断

1. Kafka 是否真实收发（F8）；2. 支付回调腿——**本轮不下结论**，已知 `/webhooks` 属 analytics 域、渠道面仅标记不预置凭证；3. 运行时拓扑未用 trace/metrics 佐证，`dependency-map.dot` 是编译期图；4. 性能面未评（无压测数据，`ci-perf-bench` 结果未取）；5. 3 个 SPA 引用但在后端字面量集合无匹配的首段（`tracking`/`performance`/`system`）为待核，不判死端点——我的抽取不覆盖 `format!` 动态拼路径。
