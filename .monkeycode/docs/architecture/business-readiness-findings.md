# 业务应用适配度发现（Business Application Fitness）

按 `business-application-fitness.md` 五维评估：**AI 编码智能体能否安全地在这个 ERP 里工作、并解释清楚业务？**
2026-11-26。不打分（评分非必需），只给判定 + 证据 + 缺口。

## 1. 业务模型清晰度 —— **强**

- 领域实体密度足够：365 个实体文件，按域成族（customer 12、inventory 11、dye 8、purchase 7、supplier 7、production/textile 各 9、quotation 5、fixed_asset 5、user 5、voucher 2…）。
- **行业语义进了代码而不只在文档里**：中文业务词表原样落库（`坯布/成品布/辅料`、`优等品/一等品/合格品`、`合格/待检/不合格`、`一等品/二等品/等外品`、色牢度 `1…5`、安全类别 `A/B/C`），并有 `industry-vocabulary.md` 配套。这是多数 ERP 仓库做不到的。
- 面料行业专属维度有结构支撑：五维（产品/批次/色号/缸号/等级）、双计量（米/公斤）、缸号 16 态、染色配方、lab-dip 打色、外协、成品布检验评分。
- 后端 301 个资源段 + 前端 114 个 views 域，能力面可从路由反读业务。
- **缺口**：能力→域的映射没有单一清单。`ARCHITECTURE.md` 的模块表已过时（Axum/主键/迁移路径均与代码不符），新智能体若先读它会被带偏。本轮 `capability-map.dot` 是第一个可核对的版本，但它仍不覆盖"每个域对应哪些权限键"。

## 2. 数据与状态理解 —— **中上，有一处结构性含糊**

强项：
- 状态词表有**唯一权威位置**（`models/status/`，14 文件，`mod.rs:16-40` 为 facade），且大小写混用是刻意且被文档点明的。
- 生命周期机制**显式分层**：统一 trait 下并存 4 种范式（缸号 DB 规则表 / 8D 枚举+payload / 定制订单纯函数 / BPM JSON 图，`utils/state_machine_trait.rs:1-5`），能按单据特性选型而不强行统一。
- 审计与追溯成体系：5 张审计表 + `business_trace` 族 + `batch_trace_log`，且 DB 侧有只追加约束（`m0136`）。
- 事务边界一致：统一 `(*db).begin()`，无闭包式；取号与 INSERT 同事务（SeaORM 在已开事务上发 SAVEPOINT）。
- outbox / 死信 / 幂等消费 / HTTP 去重四张表都在（`wechat_mp_notification_outbox`、`event_dead_letter`、`processed_event`、`http_idempotency_guard`）。

含糊处（会直接导致智能体写错）：
- **范式 ⑤：多数单据没有状态机**，直接由 service 写 `status: String`（`models/sales_order.rs:20` 是字符串列，非枚举）。合法性只靠写入点自律。
- 软删口径不统一：`is_deleted` 34 个实体、`deleted_at` 0 个，但取号与部分唯一索引谓词假定 `is_deleted` 存在（`sales_orders` 恰好没有）。
- 真实 FK 与逻辑关联混存且无标记：`production_flow_card.production_order_id` 有 `belongs_to` 却无 DB FK；`logistics_waybills.order_id` 原 FK 被显式 DROP 转多态（`migration/src/lib.rs:245-252`），参照完整性改由"写入路径事务内回查"保证——**这个约定只存在于迁移注释里**。

## 3. 端到端路径落地 —— **强，但有明确盲区**

- 已验证到位：`frontend/e2e/` 470 个 spec 按域分目录（含 `fullflow/` 全链路与 `smoke/`、`traversal/`），要求真后端 + 真 PostgreSQL，配 `e2e-authenticity-guard` 防 mock 假绿，`e2e-pairing.yml` 做功能↔用例配对棘轮，`e2e-batch.yml` 每 30 批次手动全量。
- 销售→回款链路的服务端动作路径**可直接读到**（`services/so/order_crud.rs:103,510,735` 建单三事务、`order_workflow.rs:43,127` 提交/审批/驳回/取消/发货、`:335` 补偿事务）。
- 盲区（本轮实测）：
  - 收款回填路径缺失——`paid_amount/balance_amount` 有列，但无客户付款写回的动作证据（`/webhooks` 全属 analytics 域）。这是链路最后一公里的行为空洞。
  - SPA 独有 79 个资源段、小程序独有 6 个（下线前实测，小程序已于 2026-12-24 下线）、两端共用仅 13——同一业务能力在两端不是同一条链路的两个入口，而是**两条不同链路**。
  - `services→websocket=1` 说明部分业务通知仍绕过事件总线直连传输通道。

## 4. 智能体指令使用 —— **这是本仓库最强的维度**

- `AGENTS.md` 不是构建命令清单，它写的是**业务与契约不变量**：验证方式白名单（哪些静态检查允许本地跑）、状态词表以写入方为唯一事实来源、列表名称只有一种正确写法（照抄 `PurchaseOrderDto` 的 `column_as + LeftJoin + into_model::<Dto>` 单次 JOIN 富化）、分页与错误信封的唯一形态、路由注册位置约束、七类"一律算返工"的禁止写法（兜底掩盖、`t('key')||'中文'`、裸中文、静默失败、变更日志式注释、预留抽象、改测试蒙绿）。
- 更难得的是**指向性与反指性都在**：明确告知"先读 `CODEBASE_INTERNALS.md` 与 `MEMORY.md`，否则一定改错"，同时**点名 `INTERFACES.md` 是设想稿、据它改代码即错**（AGENTS.md:11）。
- 缺陷记录留在代码里而非只留在 issue：`middleware_bootstrap.rs:106-107` 写着"RLS 曾在 auth 外侧导致静默失效"；`number_generator.rs:630-648` 写着锁 key 的跨进程局限；`response.rs:71-80` 标注 `From<PaginatedResponse>` 会丢 page/page_size 且"新代码勿用"。
- **缺口**：
  1. 没有"业务域 → 端点 → 权限键 → 页面 → e2e 用例"的映射表（本轮 `capability-map.dot` 只做了端点→域一层）。
  2. `ARCHITECTURE.md`、`INTERFACES.md` 两份**已失效文档仍在原位且无废弃标记**，靠 AGENTS.md 一段警告兜着；新智能体跳过 AGENTS.md 就会读到 `uuid 主键` 和 gRPC。
  3. 业务规则的可执行载体薄：超收容差、允差判定、锁缸口径等已拍板口径散在 `.monkeycode/docs/*ruling*.md` 与记忆中，代码侧多为 if 判断，无集中策略层。

## 5. 业务验证就绪度 —— **中高，强在静态契约、弱在行为门禁**

- 强：7 个自研契约/路由/i18n 门 + 配对棘轮 + 真实性门 + 联动矩阵门 + 中间件版本下限门；CI 28 job 聚合到 `ci-cleanup-retry`（needs 27）。fixtures/seeds 存在（打印子系统种子、BPM 定义种子、OmniAudit、权限初始化 `init_service_ops/permission.rs` 1607 行）。
- 弱：
  - 覆盖率全部 informational（`codecov.yml:8-46`），且分支 ruleset 零必需状态检查 ⇒ **全绿纯靠人守**。
  - 无门拦得住：RLS 覆盖面、层级环、迁移是否注册、前缀写法是否走常量、部署端口口径。
  - Rust 行为面无法本地验证（仓库明令禁本地 cargo），反馈回路只能靠 CI 全量 run（历史实测墙钟约 168 分钟）——这是本仓库智能体作业效率的真实上限。

## 结论

**可以安全地在其中工作，但前提是必须加载 `AGENTS.md` + `CODEBASE_INTERNALS.md`**，而不是靠读 `ARCHITECTURE.md` 或目录结构推断。
最高价值的三项改进不是拆代码，而是：① 把已拍板业务口径变成可执行断言（B1 词表收口 + 静态锁）；② 给"迁移注册完整性"和"前缀写法统一"补门（B2/B3）；③ 给失效文档加废弃标记并让 `capability-map.dot` 长出"域→端点→权限键"这一列。
