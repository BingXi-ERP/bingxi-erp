# 布行 ERP 系统模型说明（当前态）

产出技能：`system-modeler` + `c4model`（Structurizr DSL 为权威源）+ `graphviz`（能力地图用 DOT）
生成日期：2026-11-26　取证范围：`E:\work\bingxi\repo1` 工作树 `main`
权威源：`system-model.structurizr.dsl`　证据索引：`system-model.evidence.md`　能力地图：`capability-map.dot`

> **📌 小程序下线标记（2026-12-24）**：小程序已下线（用户裁定：项目只保留手机端与 Web 端）。DSL 中的 `miniprogram` 容器、`mpOperator` 角色与 `fallbackHost` 节点已标 `Offline` 标签；下文以小程序为对象的段落保留为**下线前历史事实**，不再是当前交付面。

## 目的与受众

回答一个问题：**这个系统是什么、由哪些可部署单元构成、边界在哪、谁在用、它触达谁。**
面向新加入的研发/架构/运维，以及需要判断"改动落在哪一层"的评审者。
它**不是**评审报告——风险、技术债、整改优先级在 `architecture-review.md`。

## 一句话架构

单仓四端的**模块化单体**（不是微服务）：一个 Rust/Axum 0.8 进程承载全部业务写路径，
PostgreSQL 是唯一事实来源，Redis/Elasticsearch/Kafka 三者都是**可选增强**（缺配置即降级或空转），
Vue SPA、Tauri 安卓壳两个客户端**共用同一个 `/api/v1/erp` 前缀和同一套后端契约**（微信小程序已于 2026-12-24 下线，不再是交付物；下文以小程序命名的段落为下线前历史记录）。

## 视图层级与阅读顺序

| 顺序 | 视图 | 层级 | 回答什么 |
| --- | --- | --- | --- |
| 1 | `SystemContext` | L1 | 谁在用、触达哪些外部系统、哪些是未证实的 |
| 2 | `Containers` | L2 | 四端 + 单体 + 四类存储 + 入口层怎么连 |
| 3 | `BackendComponents` | L3 | 单体内部 14 个职责面与依赖方向 |
| 4 | `capability-map.dot` | L0/L1 混合 | 55 个 URL 挂载点如何归成业务域 |

先读 1 建立边界感，再读 2 找自己要改的单元，3 只在动后端时读，4 用于回答"这个功能在哪个端点"。

## 已确认的结构事实（高置信）

- **装配是双模式的**：`main.rs:84-103`——DB 连上走完整模式，连不上降级为仅暴露 `/api/v1/erp/init/*` 三个接口的 Setup 向导；初始化成功后 `std::process::exit(0)` 交给 systemd 拉起切换（`bootstrap/routes_bootstrap.rs:126-135`）。这是本系统最特殊的一条架构决策，任何"响应信封统一"之类的论断都要排除 Setup 模式。
- **鉴权是一层洋葱而不是散落的检查**：22 个中间件在**唯一组装点** `bootstrap/middleware_bootstrap.rs:84-148` 定序，权限判定 `middleware/permission.rs` 的权限键**由 URL 段推导**（`api/v1/erp` 后第 4/5 段，动作按 query > path > method），未知资源 fail-closed 403（`:125-127`）。
  ⇒ 推论：**路径写法不统一 = 鉴权键不统一**，这不是风格问题而是安全形状问题。
- **路由注册面收敛**：44 个文件、`routes/mod.rs:create_router` 一处 nest，共 23 个显式前缀 + 14 个直挂模块 + 18 个根域 merge ≈ 55 个挂载点。
- **分层不是对称的**：179 个顶层 handler 对 222 个顶层 service 文件加 37 个 `*_ops/` 子目录；`*_service.rs` 是 facade，实现体分散在 ops 里。handler 与 service **不是一一对应**（`crm_handler.rs` 2262 行对整个 `services/crm/` 目录）。
- **持久层单库、单租户（既定口径，非缺陷）**：365 个实体文件，主键统一 `id: i32`；`company_id/org_id/tenant` 在 models 内命中 **0**——这是项目明确删除且不再恢复的架构决策（见项目记忆 `v2-repo-contract.md:23`），因此**不得把"缺多租户隔离"记为风险或整改项**。隔离机制是"数据范围四档（ALL/DEPT/SELF/CUSTOM）+ PostgreSQL RLS（task-local GUC → 连接池 `set_config`）+ 字段级脱敏"三层，粒度是**同一企业内部的用户/部门**；`company_profile` 是公司档案（服务端单例），不是租户键。
- **软删除是布尔**：`is_deleted` 出现在 34 个实体，`deleted_at` 出现 **0** 次。
- **审计是体系不是单表**：`audit_log` / `omni_audit_log` / `customer_audit_log` / `permission_change_audit` / `pii_reveal_audit` 五张，外加 `business_trace` 族与 `batch_trace_log`；`m0136` 给 audit_logs 加了**只追加**约束。
- **事件出站有 DB outbox 形态的证据**：`wechat_mp_notification_outbox`、`event_dead_letter`、`processed_event`（幂等消费）、`http_idempotency_guard`。
- **移动端是壳不是重写**：Tauri v2 壳 `frontendDist: ../dist`，直接复用 Web 产物与 httpOnly+CSRF 会话（`mobile-app/src-tauri/src/lib.rs:61`），全仓无独立 SDK 包。
- **入口层同机**：nginx listen 80 伺服 `frontend/dist` 并反代后端 upstream；**SPA 不由后端托管**（后端全库无 `ServeDir`/`RustEmbed`），后端 `/static/*` 伺服的是上传/导出产物。

## 被本轮取证推翻或修正的既有说法

| 既有说法（`.monkeycode/docs/ARCHITECTURE.md`） | 代码事实 | 证据 |
| --- | --- | --- |
| Axum 0.7 | Axum **0.8** | `backend/Cargo.toml:12` vs `ARCHITECTURE.md:16` |
| 迁移在 `backend/migrations/` | 独立 crate **`backend/migration/src/domain/`**，134 个 `m0*.rs`，最大编号 **m0141** | `Cargo.toml:136`、`migration/src/lib.rs:286-379` vs `ARCHITECTURE.md:68` |
| models 326 个文件 | **365** 个 | `backend/src/models/` 计数 vs `ARCHITECTURE.md:63,109` |
| ER 图主键 `uuid id PK` | 全部 **`id: i32`** | `models/sales_order.rs:11`、`customer.rs:12` vs `ARCHITECTURE.md:260,268,293,302` |
| 销售订单列 `order_number` / `user_id` | 实为 **`order_no`** / **`created_by`**（无 `user_id` 列） | `models/sales_order.rs:12,41` vs `ARCHITECTURE.md:294,296` |
| PostgreSQL 15+ / Redis 7.0+ | 代码未硬编 PG 版本；CI 服务镜像下限 **postgres:16-alpine** | `compose.scan-baseline.yml:19-21` vs `ARCHITECTURE.md:20-21` |
| Redis 用途"缓存和限流" | 另含 JTI 黑名单、权限缓存、WS 广播；且**未配置即 no-op** | `utils/redis_cache.rs:40-54` |
| 未提及 Kafka / Elasticsearch | 两者均在依赖与代码中（Kafka 可选） | `Cargo.toml:74,139`、`search/elastic.rs:185-245` |

## 低置信与未知（不得当作已确认架构）

1. **Kafka 是否真实收发**——依赖、`KAFKA_*` 配置面（`settings.rs:1164-1182`）、`event_kafka.rs` 与 1380 行载荷模块都在，但启动装配点未见 producer 初始化。待验证：`bootstrap/service_bootstrap.rs` 的挂载段。
2. **支付链路**——只有渠道配置面，**回调端点未证实存在**（`/webhooks` 全在 analytics 域）。图中刻意画成 Unknown 虚线，不得当已验证链路使用。
3. **客户门户边界**——路由与 views 存在，账号显式绑定与只读面裁剪的落地范围待回读 `business-caliber-ruling-2026-11-16.md` 对应的实际实现。
4. **小程序面向谁**——196 页、分包齐全，但使用者是员工还是客户未由代码或权限矩阵确认（标 low）；小程序已于 2026-12-24 下线，本项随之关闭。
5. **`duibu.cn` 回退主机**——`miniprogram/envConfig.js:44-77` 的 rootHost 指向第三方域名，用途未知；若构成数据出境路径需并入合规评估（小程序下线后该路径不再可达，随之关闭）。
6. **AI 服务出网与否**——`handlers/advanced/` 六类端点与模型管理表存在，外部推理供应商与协议未确认。

## 与部署拓扑的边界

本模型是**逻辑视图**。运行形态（单台 Linux、`/opt/bingxi-erp`、systemd `bingxi-backend.service`、nginx 同机、CI 28 job 全 `ubuntu-latest`、无任何 Dockerfile/compose 清单）记在 `deployment-topology.dot`，两者不混画。

## 怎么看图

用 Qoder 的 **Structurizr DSL 查看器**打开 `system-model.structurizr.dsl` 即可看到三张 C4 视图；
`Inferred` 标签为橙色虚线框、`Unknown` 为红色虚线半透明，样式即置信度，不要凭颜色误读为已确认。
重生成方式：改 DSL 源而非改渲染产物；证据行号变动后同步 `system-model.evidence.md`。
