# 小程序阶段 3：消息/通知垂直切片设计

- 日期：2026-11-30
- 基线：`901ac3d2129678b827d8a510c77d19341340dd8e`（PR #1404 合并提交）
- 工作树：`E:/work/bingxi/wt-miniapp-phase3`
- 状态：设计已确认，待用户复核本规格后编写实施计划

## 1. 背景与目标

阶段 1 平台底座与阶段 2 核心交易链路已合并。阶段 3 按旧主包、`packageA`、`packageB`、`packageC` 逐域迁移，首个切片选择风险最低的“消息/通知”。

本切片交付三个页面：

1. 消息中心：未读角标、通知/公告双 tab。
2. 消息列表：系统通知分页、筛选、已读与删除。
3. 消息详情：通知或公告详情、安全富文本、内部动作跳转。

目标是在不引入平行业务接口、不改变旧 `miniprogram/` 的前提下，建立阶段 3 可复用的逐域迁移与验收范式，并同时闭环现有 OA 公告越权与通知已读权限缺陷。

## 2. 旧页面映射与行为边界

| 旧页面                                                       | 新页面                                                           | 迁移决定                                                                          |
| ------------------------------------------------------------ | ---------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `miniprogram/pages/customer-management/news/index.js`        | `features/notifications/pages/center/index`                      | 保留消息中心与未读计数；移除无后端等价物的反馈、店铺动态入口                      |
| `miniprogram/pages/customer-management/sys-message/index.js` | `features/notifications/pages/list/index` + `pages/detail/index` | 重做分页与详情，不再使用 `content/totalPage/size`，不再保留未绑定点击和本地假状态 |
| `miniprogram/pages/index/index.js` 首页公告弹窗              | 消息中心“公告”tab + 详情页                                       | 使用真实 OA 公告端点；取消本地“不再提示”，服务端未提供该能力                      |

明确不迁移：

- `/app-api/message/shop`、`/message/feedback/list`：新后端无等价能力，不做假入口。
- 通知设置写：旧三页未包含独立设置页，本切片不扩展范围。
- OA 公告新建、发布、归档：属于管理面，普通读者切片不包含。
- 微信原生手机号授权：仍由真机人工验收，不由 automator 代替。

## 3. 架构与文件结构

新增 `miniapp/src/features/notifications/`：

```text
features/notifications/
├─ index.ts
├─ types.ts
├─ services/
│  ├─ notifications.ts
│  └─ announcements.ts
├─ composables/
│  ├─ useNotificationCenter.ts
│  ├─ useNotifications.ts
│  └─ useAnnouncements.ts
├─ components/
│  ├─ NotificationCard.vue
│  └─ AnnouncementCard.vue
└─ pages/
   ├─ center/index.vue
   ├─ list/index.vue
   └─ detail/index.vue
```

共享增量：

- `shared/api/contracts.ts`：新增通知与 OA 公告路径常量。
- `shared/ui/SafeRichText.vue`：富文本白名单渲染。
- `shared/ui/StatusTag.vue` 与 `shared/trade.ts`：新增通知/OA 状态域。
- `shared/i18n/zh-CN.ts`、`en-US.ts`：新增完整中英文案。
- `features/workspace/pages/index/index.vue`：消息中心入口与未读角标。
- `pages.json`：注册三个页面。

依赖方向保持不变：页面 → composable → service → `shared/api` → `uni.request`。feature 之间只通过公开入口引用，页面不得直接拼 URL 或调用 `uni.request`。

## 4. 页面与交互

### 4.1 消息中心

- 进入页面时并行读取未读数、通知第一页、公告第一页。
- 顶部显示未读数；通知 tab 展示最近通知，公告 tab 展示最近公告。
- 公告 tab 仅在 `session.can('oa-announcements:read')` 为真时显示；无权限用户不看到空壳入口。
- 点击通知/公告进入详情页。
- 下拉刷新重新读取三个数据源；失败使用 `StateView` 重试，不清空成假空态。

### 4.2 消息列表

- `kind=notification|announcement` 决定数据源。
- 通知筛选：`UNREAD/READ/PROCESSED` 与 `INTERNAL/EMAIL/SMS/SYSTEM`。
- 公告筛选：类型 `NOTICE/ANNOUNCEMENT/NEWS`、置顶；普通读者固定 `PUBLISHED`。
- 分页使用 `onReachBottom`，合并时按 id 去重。
- 通知卡片支持单条已读和删除；删除需二次确认，成功后重新读取当前页与未读数。
- 公告卡片不提供管理动作。

### 4.3 消息详情

- `kind=notification|announcement&id=<正整数>`。
- 通知详情使用现有 `GET /notifications/{id}`；该端点会将 `UNREAD` 自动标记为 `READ`，成功后通过事件刷新中心未读数。
- 公告详情仅返回当前用户可见的 `PUBLISHED` 公告；越权或不存在统一返回 404。
- 内容使用 `SafeRichText`，不直接注入原始 HTML。
- `action_url` 仅允许白名单内部路由；外部地址、协议相对地址、未知页面一律禁用并记录显式日志。

## 5. 契约

### 5.1 通知

| 方法   | 路径                                     | 用途           | 响应                              |
| ------ | ---------------------------------------- | -------------- | --------------------------------- |
| GET    | `/api/v1/erp/notifications`              | 列表           | `data{list,total,page,page_size}` |
| GET    | `/api/v1/erp/notifications/{id}`         | 详情并自动已读 | `data<Notification>`              |
| GET    | `/api/v1/erp/notifications/unread-count` | 未读数         | `data<number>`                    |
| POST   | `/api/v1/erp/notifications/{id}/read`    | 单条已读       | `data:null`                       |
| POST   | `/api/v1/erp/notifications/batch-read`   | 批量已读       | `data<number>`                    |
| POST   | `/api/v1/erp/notifications/read-all`     | 全部已读       | `data<number>`                    |
| DELETE | `/api/v1/erp/notifications/{id}`         | 软删除         | `data:null`                       |

通知列表保留现有 `data.list` 分页例外，不在此切片改变 Web/旧小程序契约；TypeScript 与 Zod 必须显式建模该例外，禁止兜底探测 `items`。

状态：`UNREAD/READ/PROCESSED/DELETED`；列表排除 `DELETED`，筛选仅接受 `UNREAD/READ/PROCESSED`。类型：`INTERNAL/EMAIL/SMS/SYSTEM`；模型另有 `WEBHOOK`，当前查询不支持，按未知筛选显式失败。

### 5.2 OA 公告

| 方法 | 路径                                | 用途         | 响应                               |
| ---- | ----------------------------------- | ------------ | ---------------------------------- |
| GET  | `/api/v1/erp/oa-announcements`      | 可见公告列表 | `data{items,total,page,page_size}` |
| GET  | `/api/v1/erp/oa-announcements/{id}` | 可见公告详情 | `data<OaAnnouncement>`             |

状态：`DRAFT/PUBLISHED/ARCHIVED`。普通读者只能读取 `PUBLISHED`；管理角色保留按状态查询与查看草稿/归档的能力。

类型：`NOTICE/ANNOUNCEMENT/NEWS`。可见范围：`ALL/DEPT/ROLE/CUSTOM`。

### 5.3 运行时校验

- 所有响应通过 Zod `strictObject` 校验；缺键、类型错误、未知状态显式抛 `AppError`。
- `business_id` 必须是安全整数或 `null`；超出 JS 安全整数范围显式失败。
- 日期时间必须是字符串；可空字段必须为 `null` 或对应类型，不允许缺键。
- 通知列表的 `list` 与 OA 列表的 `items` 分别建模，不互相兜底。

## 6. 安全修复

### 6.1 通知已读权限

当前 `POST /notifications/{id}/read`、`/batch-read`、`/read-all` 末段不是动作关键字，会被方法派生为 `create`，导致只有 `notifications:create` 的角色能标记已读。

修复要求：

- 仅对上述三个精确路由派生 `notifications:read`。
- 不全局把任意 `/read` 末段放宽为 `read`，避免影响其他资源。
- 权限目录与运行期派生保持同源，并增加精确路由回归测试。

### 6.2 通知状态与查询

- `status`、`notification_type` 未知值返回 400，不再静默退化为无筛选。
- `mark_as_read` 只更新 `UNREAD`；`PROCESSED` 不被降级为 `READ`。
- 批量已读继续保持仅更新属于当前用户的 `UNREAD` 记录。
- 详情、已读、删除继续严格校验 `user_id` 归属。

### 6.3 OA 公告可见性

- 非管理角色列表默认 `status=PUBLISHED`；显式请求 `DRAFT/ARCHIVED` 返回 403。
- 非管理角色详情必须同时满足 `status=PUBLISHED` 与 `is_visible_to_user`；否则返回 404，避免 IDOR 枚举。
- 管理角色判定复用权限中间件同一 `role_permission` 事实源，不另写角色白名单。
- `ALL/DEPT/ROLE/CUSTOM` 的判定逻辑保持不变，列表与详情共用。

### 6.4 富文本与动作链接

- 新增 `htmlparser2` 依赖，在 `shared/utils/rich-text.ts` 中解析并重建节点。
- 允许标签：`p/br/strong/b/em/i/u/ul/ol/li/blockquote/h1/h2/h3`。
- 允许属性：仅 `a[href]`；`href` 必须是 `/` 开头的内部路径，并通过页面白名单。
- 移除 `script/style/iframe/object/embed/img` 及全部事件属性；图片仅保留替代文本。
- `SafeRichText.vue` 只接收净化后的节点数组，禁止接收原始 HTML 字符串。

## 7. 状态、错误与日志

- 页面状态统一为 `loading/empty/error/success`，使用现有 `StateView`。
- 401 由共享客户端回读会话；403 显示权限拒绝；404 显示不存在或不可见；5xx 保留 `trace_id`。
- 列表失败不清空成“暂无数据”；空数据必须来自成功响应。
- 关键动作记录显式日志：列表加载、分页、已读、删除、公告筛选、详情打开、链接拦截。
- 日志不得包含 Cookie、token、手机号或完整敏感内容。

## 8. 测试与验收

### 8.1 单元与组件测试

- 通知/OA Zod schema：合法响应、缺键、错类型、未知状态、危险整数。
- service：路径参数、分页例外、筛选、已读/删除、详情自动已读、链接拦截。
- composable：分页合并、筛选重置、失败重试、空态与加载态。
- 页面：中心权限 tab、列表分页、详情跳转、删除确认、未读刷新。
- `SafeRichText`：脚本/事件属性/外链/协议相对链接/未知页面/允许标签。

### 8.2 后端测试

- 权限派生：三个通知已读路由精确为 `read`，其他资源不回归。
- 通知查询：未知状态/类型 400；`PROCESSED` 不被已读动作降级。
- OA：非管理员默认仅 `PUBLISHED`；显式草稿/归档 403；详情范围过滤；管理员行为不变。
- 真实 PostgreSQL 集成测试覆盖通知归属与 OA 范围，不使用 mock。

### 8.3 静态与 CI

- `miniapp-checks`：typecheck、lint、Prettier、完整 Vitest、契约、页面、架构、源码扫描、微信构建、包体积。
- `miniapp-windows-build`：Windows Rust release 后端构建、uni-app 微信构建、包体积。
- 路由快照逐字节不变；本切片不新增 URL。
- 旧 `miniprogram/` 与 `.github/workflows/ci-cd.yml` 无 diff。

### 8.4 本机运行时

- 使用已登录微信开发者工具 MCP 打开真实构建产物。
- 验证 `loginExpired=false`、currentPage/pageStack、WXML/截图、真实 `wx.login` code。
- 真实后端与 PostgreSQL 可用时，验证中心、列表、详情、已读、删除、公告范围与越权 404。
- GitHub-hosted CI 不执行人工扫码或登录依赖 automator，不用 skip/mock 冒充运行时通过。

## 9. 交付与回退

- 新分支：`feat/miniapp-phase3-notifications`。
- 每个独立修复一个 commit，Conventional Commits 且 scope 必填。
- PR 必须绑定完整 head SHA 与全部 CI 结论；未全绿不合并。
- 本切片不删除旧 `miniprogram/`，不修改旧发布入口，不触碰生产配置。
- 任一端点行为或权限修复出现回归，回退对应提交，不通过前端兜底掩盖。

## 10. 完成定义

- 三个页面可达、权限正确、数据真实、操作成功、异常可恢复。
- 通知已读权限与 OA 越权缺陷有测试证明闭环。
- 无假入口、假保存、假删除、空成功提示或静默失败。
- 静态门、Windows 构建和本机运行时证据齐全。
- 阶段 3 整体仍未完成；数据中心、需求、营销、个人中心、设置、设备、搜索、注册按后续切片继续。

## 11. Task 5 验收证据追加（2026-12-01，本机 UTC+08:00）

本节只追加执行事实，不修改上文设计或完成定义。详细记录与运行时前置条件见 [阶段验收记录 §10](../../plans/miniapp-phase1-acceptance.md#10-阶段-3-消息通知切片task-5-交付记录)。

- 范围：`E:/work/bingxi/wt-miniapp-phase3`，分支 `feat/miniapp-phase3-notifications`；静态复验的源码 HEAD 为 `53d4d322f551bcc673109552d74dba51ad1663da`，另含本次新增运行时 spec。Task 5 测试/文档提交完整 SHA 由指定任务报告登记；没有新 HEAD 的远程 CI 结论。
- 运行时源码：`miniapp/tests/e2e/notifications.spec.ts`，静态收集 9 条，覆盖密码登录/中心计数、详情自动已读与角标回读、原生确认删除、无公告权限入口、草稿 404，以及 `ALL/DEPT/ROLE/CUSTOM` 的列表/详情可见性；后三类还断言未命中读者列表不可见、详情 404。
- 数据链路约束：真实 API 创建 UUID 隔离的角色、部门、用户、通知和公告；只读 psql 验证 PostgreSQL 及同库用户、通知持久化状态。必须使用隔离 `_test` 数据库、管理员测试凭据、真实后端及已登录开发者工具；没有 mock、路由拦截或共享列表恰好一行假设。当前仅写源码和静态收集，没有执行数据创建或业务请求。
- 完整静态门：移除生成 manifest 后执行 `MINIAPP_SKIP_INSTALL=1 npm --prefix miniapp run check:static`，最终退出码 0，`MINIAPP_STATIC_GREEN`。单元/契约测试 **48 files / 728 tests**；契约 **62/0**；页面 **24/0**；架构、源码扫描均通过；微信构建完成，包体积 **684KB / 2048KB**。构建不是开发者工具运行时验收。
- 静态门曾发现工作台跨 feature 导入内部 service，已在 `53d4d322f` 中改为现有公开入口，未修改判定器或放宽断言；完整静态门随后复跑通过。
- 路由快照：**1852 条端点逐字节一致**，退出码 0，没有重写快照。
- Rust 格式：计划原文根目录 cargo 命令缺 manifest，指定 backend 后触发 Windows 命令长度限制；改按仓库约定对 backend（含 migration）全部 **1983 个跟踪 Rust 文件 / 20 批**执行 `rustfmt --check --edition 2024 --config-path backend/rustfmt.toml`，**0 失败**。未执行 Rust 编译、测试或真实 PostgreSQL 集成测试。
- 验证过程保留一条既有基础设施间歇失败：首次迁移的 automator 启动测试曾因 `.ide` 端口文件超时失败，日志 `IDE launch count: 1`，证据指向 200ms warmup 与 Windows 子进程启动/迁移夹具的时序竞争；未改断言、超时或测试源码。原场景定向复测通过，随后完整复跑 728/728、静态门通过；不宣称该历史竞态已修复。
- 工具链警告保留：既有单测 `picker` 组件解析警告、Zod 的 Rollup 注释位置警告未消除或抑制；静态门成功不代表零警告。
- 相对切片基线 `901ac3d2129678b827d8a510c77d19341340dd8e`，旧 `miniprogram/` 与 `.github/workflows/ci-cd.yml` 无 diff。没有 push、创建/更新 PR、合并或生成仓库外 PR 正文源。
- **本机 MCP 待重连验收，完整业务 E2E 未执行**。本次没有 `loginExpired=false`、currentPage/pageStack、WXML、截图或真实 `wx.login` code 证据；不把历史阶段 1 证据移作本切片通过结论。
- 总体继续为 **BLOCKED / NOT ACCEPTED**。本节不宣称消息/通知运行时已验收，不宣称阶段 3/4 完成，不解除真机与远程 CI 阻断。
