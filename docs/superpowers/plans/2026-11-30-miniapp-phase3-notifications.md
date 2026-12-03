# 小程序阶段 3：消息/通知实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付消息中心、通知列表、通知/公告详情三个真实页面，并闭环通知已读权限与 OA 公告越权缺陷。

**Architecture:** 在现有 `features/<domain> + shared` 模块化单体中新增 `notifications` 域，复用 `apiClient`、Zod、Wot、页面模板和权限模型。后端只修复既有端点行为，不新增 URL、不改变通知 `data.list` 分页例外；OA 读者按发布状态与可见范围过滤。

**Tech Stack:** uni-app、Vue 3、TypeScript、Zod、Wot Design Uni、Vitest、Rust/Axum/SeaORM/PostgreSQL、htmlparser2。

**Spec:** `docs/superpowers/specs/2026-11-30-miniapp-phase3-notifications-design.md`

## Global Constraints

- 全程中文；每项修复一个 commit，Conventional Commits 且 scope 必填。
- 禁止 mock、假数据、空数组兜底、静默失败和放宽断言蒙绿。
- 页面 → composable → service → `shared/api` → `uni.request`；页面不得直接拼 URL。
- 响应键名以 handler/Model/DTO 为准；通知列表显式使用 `data.list`，OA 列表使用 `data.items`。
- 状态逐字符匹配写入方：通知 `UNREAD/READ/PROCESSED/DELETED`，OA `DRAFT/PUBLISHED/ARCHIVED`。
- 新文案必须中英双语齐全，禁止 `.vue/.ts` 裸中文。
- 旧 `miniprogram/` 与 `.github/workflows/ci-cd.yml` 不修改。
- 本地禁止 `cargo build/test`；Rust 仅 `cargo fmt --check`，类型与集成测试走远程 CI。
- 小程序前端构建和本机 MCP 运行时验证按用户已授权范围执行。
- PR CI 只跑 `miniapp-checks` 与 `miniapp-windows-build`；登录依赖运行时只在本机 MCP 验收。
- 本切片完成后继续数据中心、需求、营销、个人中心、设置、设备、搜索、注册，再进入阶段 4 全量验收；后续域同样先落规格与测试，不因“一起弄”跳过设计门。

---

### Task 1: 后端安全与契约行为修复

**Files:**

- Modify: `backend/src/middleware/permission.rs:287-318,649`
- Modify: `backend/src/handlers/notification_handler.rs:20-81`
- Modify: `backend/src/services/notification_service.rs:430-447`
- Modify: `backend/src/handlers/oa_announcement_handler.rs:47-70`
- Modify: `backend/src/services/oa_announcement_service.rs:211-215,402-461`
- Test: `backend/tests/middleware_permission_test.rs:185-229`
- Create: `backend/tests/contract_notification_oa_visibility_test.rs`

**Interfaces:**

- Consumes: `extract_action_from_path`、`NotificationService`、`OaAnnouncementService`、`check_permission`。
- Produces: 通知已读路由派生 `read`；未知筛选 400；`PROCESSED` 不被降级；OA `list_for_user(..., can_manage)` 与 `get_for_user(..., can_manage)`。

- [ ] **Step 1: 写权限派生失败测试**

在 `backend/tests/middleware_permission_test.rs` 新增：

```rust
#[test]
fn notification_read_routes_derive_read_only_for_notifications() {
    assert_eq!(
        extract_action_from_path("/api/v1/erp/notifications/123/read"),
        Some("read".to_string())
    );
    assert_eq!(
        extract_action_from_path("/api/v1/erp/notifications/batch-read"),
        Some("read".to_string())
    );
    assert_eq!(
        extract_action_from_path("/api/v1/erp/notifications/read-all"),
        Some("read".to_string())
    );
    assert_eq!(
        extract_action_from_path("/api/v1/erp/sales/orders/123/read"),
        None
    );
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `cargo test --test middleware_permission_test notification_read_routes_derive_read_only_for_notifications`

Expected: FAIL，三个通知路由当前返回 `None`。

- [ ] **Step 3: 实现精确路由派生**

在 `extract_action_from_path` 的 `rollback` 特例之后、通用映射表之前加入：

```rust
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let notification_read = match (parts.len(), last_segment) {
        (6, "read") if parts[3] == "notifications" && parts[4].parse::<i32>().is_ok() => true,
        (5, "batch-read" | "read-all") if parts[3] == "notifications" => true,
        _ => false,
    };
    if notification_read {
        return Some(ACTION_READ.to_string());
    }
```

将 `check_permission` 改为 `pub(crate) async fn check_permission`，供 OA handler 复用同一权限事实源。

- [ ] **Step 4: 运行权限测试确认通过**

Run: `cargo test --test middleware_permission_test notification_read_routes_derive_read_only_for_notifications`

Expected: PASS。

- [ ] **Step 5: 写通知查询与状态失败测试**

在 `backend/tests/contract_notification_oa_visibility_test.rs` 创建纯函数/服务测试骨架：

```rust
mod test_common;

use bingxi_backend::services::notification_service::NotificationService;
use bingxi_backend::services::oa_announcement_service::{OaAnnouncementQuery, OaAnnouncementService};
use bingxi_backend::services::test_common::setup_test_db;
use chrono::Utc;
use sea_orm::{ActiveModelTrait, Set};
use std::sync::Arc;

#[tokio::test]
async fn processed_notification_is_not_downgraded_by_mark_as_read() {
    let db = Arc::new(setup_test_db().await);
    let service = NotificationService::new(db.clone());
    // 使用测试夹具插入当前用户 PROCESSED 通知后调用 mark_as_read；
    // 断言 status 仍为 PROCESSED，read_at/processed_at 不被覆盖。
}
```

同一文件增加 OA 测试：

```rust
#[tokio::test]
async fn oa_reader_cannot_list_or_read_unpublished_or_invisible_announcement() {
    let db = Arc::new(setup_test_db().await);
    let service = OaAnnouncementService::new(db.clone());
    let now = Utc::now();

    let user = bingxi_backend::models::user::ActiveModel {
        username: Set("oa-reader".into()),
        password_hash: Set("test-only".into()),
        is_active: Set(true),
        is_totp_enabled: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    let draft = bingxi_backend::models::oa_announcement::ActiveModel {
        title: Set("draft".into()),
        content: Set("draft".into()),
        announcement_type: Set("NOTICE".into()),
        publish_date: Set(now.date_naive()),
        effective_date: Set(now.date_naive()),
        publisher_id: Set(user.id),
        status: Set("DRAFT".into()),
        is_top: Set(false),
        visibility_scope: Set("ALL".into()),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(db.as_ref())
    .await
    .unwrap();

    let query = OaAnnouncementQuery {
        status: None,
        announcement_type: None,
        is_top: None,
        page: None,
        page_size: None,
    };
    let page = service
        .list_for_user(query, user.id, None, None, false)
        .await
        .unwrap();
    assert!(page.items.iter().all(|item| item.status == "PUBLISHED"));
    assert!(service
        .get_for_user(draft.id, user.id, None, None, false)
        .await
        .is_err());
}
```

- [ ] **Step 6: 运行测试确认失败**

Run: `cargo test --test contract_notification_oa_visibility_test`

Expected: FAIL，当前服务签名不含 `can_manage`，且 `mark_as_read` 会把 `PROCESSED` 降为 `READ`。

- [ ] **Step 7: 实现通知修复**

`notification_handler.rs` 将筛选解析改为显式匹配：

```rust
    let status = match query.status.as_deref() {
        None => None,
        Some("UNREAD") => Some(NotificationStatus::Unread),
        Some("READ") => Some(NotificationStatus::Read),
        Some("PROCESSED") => Some(NotificationStatus::Processed),
        Some(value) => {
            return Err(AppError::validation_displayable(format!(
                "Invalid notification status: {value}"
            )))
        }
    };
```

`notification_type` 同样对未知值返回 400。`mark_as_read` 仅在 `UNREAD` 时更新：

```rust
    if notification.status != NotificationStatus::Unread {
        return Ok(());
    }
```

- [ ] **Step 8: 实现 OA 修复**

`OaAnnouncementService`：

```rust
    pub async fn list_for_user(
        &self,
        mut query: OaAnnouncementQuery,
        user_id: i32,
        department_id: Option<i32>,
        role_id: Option<i32>,
        can_manage: bool,
    ) -> Result<PaginatedResponse<OaAnnouncementModel>, AppError> {
        if !can_manage {
            if let Some(status) = query.status.as_deref() {
                if status != "PUBLISHED" {
                    return Err(AppError::permission_denied("只能查看已发布公告"));
                }
            }
            query.status = Some("PUBLISHED".to_string());
        }
        // 既有查询与可见性过滤逻辑保持不变。
    }

    pub async fn get_for_user(
        &self,
        id: i32,
        user_id: i32,
        department_id: Option<i32>,
        role_id: Option<i32>,
        can_manage: bool,
    ) -> Result<Option<OaAnnouncementModel>, AppError> {
        if can_manage {
            return self.get_by_id(id).await;
        }
        let model = self.get_by_id(id).await?.ok_or_else(|| AppError::not_found("公告不存在"))?;
        if model.status != "PUBLISHED"
            || !Self::is_visible_to_user(&model, user_id, department_id, role_id)
        {
            return Err(AppError::not_found("公告不存在"));
        }
        Ok(Some(model))
    }
```

`oa_announcement_handler.rs` 不再重新导出宏生成的 `get`，改为手写：

```rust
pub async fn get(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<i32>,
) -> Result<Json<ApiResponse<OaAnnouncementModel>>, AppError> {
    let can_manage = match auth.role_id {
        Some(role_id) => {
            crate::middleware::permission::check_permission(
                &state.db,
                role_id,
                "oa-announcements",
                None,
                "create",
            )
            .await
        }
        None => false,
    };
    let service = OaAnnouncementService::new(state.db.clone());
    let announcement = service
        .get_for_user(id, auth.user_id, auth.department_id, auth.role_id, can_manage)
        .await?
        .ok_or_else(|| AppError::not_found("公告不存在"))?;
    Ok(Json(ApiResponse::success(announcement)))
}
```

`list` 同样计算 `can_manage` 并传入 `list_for_user`。

- [ ] **Step 9: 运行后端测试与格式检查**

Run:

```bash
cargo fmt --all --check
cargo test --test middleware_permission_test
cargo test --test contract_notification_oa_visibility_test
```

Expected: 全部 PASS；远程 CI 复验类型与真实 PostgreSQL 行为。

- [ ] **Step 10: 提交**

```bash
git add backend/src/middleware/permission.rs backend/src/handlers/notification_handler.rs backend/src/services/notification_service.rs backend/src/handlers/oa_announcement_handler.rs backend/src/services/oa_announcement_service.rs backend/tests/middleware_permission_test.rs backend/tests/contract_notification_oa_visibility_test.rs
git commit -m "fix(backend): 收紧通知已读权限与公告可见范围"
```

---

### Task 2: 共享契约、状态与安全富文本

**Files:**

- Modify: `miniapp/package.json`
- Modify: `miniapp/package-lock.json`
- Modify: `miniapp/src/shared/api/contracts.ts`
- Modify: `miniapp/src/shared/trade.ts`
- Modify: `miniapp/src/shared/ui/StatusTag.vue`
- Modify: `miniapp/src/shared/i18n/zh-CN.ts`
- Modify: `miniapp/src/shared/i18n/en-US.ts`
- Create: `miniapp/src/shared/utils/rich-text.ts`
- Create: `miniapp/src/shared/ui/SafeRichText.vue`
- Test: `miniapp/tests/unit/rich-text.test.ts`

**Interfaces:**

- Consumes: `htmlparser2`、现有 `StatusTag`、i18n。
- Produces: `NOTIFICATIONS_PATH`、`NOTIFICATION_DETAIL_PATH`、`NOTIFICATION_UNREAD_COUNT_PATH`、`NOTIFICATION_READ_PATH`、`NOTIFICATION_BATCH_READ_PATH`、`NOTIFICATION_READ_ALL_PATH`、`OA_ANNOUNCEMENTS_PATH`、`OA_ANNOUNCEMENT_DETAIL_PATH`；`sanitizeRichText(source: string): RichTextNode[]`。

- [ ] **Step 1: 写富文本失败测试**

```ts
import { describe, expect, it } from "vitest";
import { sanitizeRichText } from "../../src/shared/utils/rich-text";

describe("sanitizeRichText", () => {
  it("keeps allowed formatting and removes executable content", () => {
    const nodes = sanitizeRichText(
      '<p>hello <strong>world</strong><script>alert(1)</script><img src="https://evil.test/x" onerror="x"></p>',
    );
    expect(JSON.stringify(nodes)).toContain("hello");
    expect(JSON.stringify(nodes)).toContain("strong");
    expect(JSON.stringify(nodes)).not.toContain("script");
    expect(JSON.stringify(nodes)).not.toContain("onerror");
    expect(JSON.stringify(nodes)).not.toContain("evil.test");
  });

  it("allows only internal whitelisted links", () => {
    const nodes = sanitizeRichText(
      '<a href="/features/orders/pages/detail/index?id=1">order</a><a href="https://evil.test">bad</a>',
    );
    const text = JSON.stringify(nodes);
    expect(text).toContain("/features/orders/pages/detail/index?id=1");
    expect(text).not.toContain("https://evil.test");
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/rich-text.test.ts`

Expected: FAIL，模块不存在。

- [ ] **Step 3: 安装依赖并实现净化器**

Run: `npm --prefix miniapp install htmlparser2@^12.0.0`

实现 `rich-text.ts`：

```ts
import { DomUtils, parseDocument } from "htmlparser2";

export interface RichTextNode {
  name: string;
  attrs?: Record<string, string>;
  children?: RichTextNode[];
  text?: string;
}

type DomNode = ReturnType<typeof DomUtils.getChildren>[number];

const ALLOWED_TAGS = new Set([
  "p",
  "br",
  "strong",
  "b",
  "em",
  "i",
  "u",
  "ul",
  "ol",
  "li",
  "blockquote",
  "h1",
  "h2",
  "h3",
  "a",
]);
const ALLOWED_ROUTES = [
  "/features/orders/pages/detail/index",
  "/features/customers/pages/detail/index",
  "/features/products/pages/products/detail",
  "/features/payments/pages/detail/index",
  "/features/sales-returns/pages/detail/index",
];

function safeHref(value: string): string | undefined {
  if (!value.startsWith("/") || value.startsWith("//")) return undefined;
  const path = value.split("?")[0];
  return ALLOWED_ROUTES.some(
    (route) => path === route || path.startsWith(`${route}/`),
  )
    ? value
    : undefined;
}

export function sanitizeRichText(source: string): RichTextNode[] {
  const document = parseDocument(source);
  const walk = (node: DomNode): RichTextNode | null => {
    if (node.type === "text")
      return node.data ? { name: "#text", text: node.data } : null;
    if (node.type !== "tag" || !ALLOWED_TAGS.has(node.name)) {
      return DomUtils.getChildren(node)
        .map((child) => walk(child))
        .filter((child): child is RichTextNode => child !== null)
        .flatMap((child) =>
          child.name === "#text" || ALLOWED_TAGS.has(child.name)
            ? [child]
            : (child.children ?? []),
        );
    }
    const result: RichTextNode = { name: node.name };
    if (node.name === "a") {
      const href = node.attrib.href ? safeHref(node.attrib.href) : undefined;
      if (href) result.attrs = { href };
    }
    const children = DomUtils.getChildren(node)
      .map((child) => walk(child))
      .filter((child): child is RichTextNode => child !== null);
    if (children.length > 0) result.children = children;
    return result;
  };
  return DomUtils.getChildren(document)
    .map((child) => walk(child))
    .filter((child): child is RichTextNode => child !== null)
    .flatMap((child) =>
      child.name === "#text" || ALLOWED_TAGS.has(child.name)
        ? [child]
        : (child.children ?? []),
    );
}
```

- [ ] **Step 4: 实现 SafeRichText 组件**

```vue
<template>
  <rich-text :nodes="nodes" />
</template>

<script setup lang="ts">
import { computed } from "vue";
import { sanitizeRichText } from "../utils/rich-text";

const props = defineProps<{ content: string }>();
const nodes = computed(() => sanitizeRichText(props.content));
</script>
```

- [ ] **Step 5: 增加契约、状态与 i18n**

在 `contracts.ts` 增加：

```ts
export const NOTIFICATIONS_PATH = `${API_BASE_PATH}/notifications`;
export const NOTIFICATION_DETAIL_PATH = `${NOTIFICATIONS_PATH}/{id}`;
export const NOTIFICATION_UNREAD_COUNT_PATH = `${NOTIFICATIONS_PATH}/unread-count`;
export const NOTIFICATION_READ_PATH = `${NOTIFICATION_DETAIL_PATH}/read`;
export const NOTIFICATION_BATCH_READ_PATH = `${NOTIFICATIONS_PATH}/batch-read`;
export const NOTIFICATION_READ_ALL_PATH = `${NOTIFICATIONS_PATH}/read-all`;
export const OA_ANNOUNCEMENTS_PATH = `${API_BASE_PATH}/oa-announcements`;
export const OA_ANNOUNCEMENT_DETAIL_PATH = `${OA_ANNOUNCEMENTS_PATH}/{id}`;
```

在 `trade.ts` 增加：

```ts
export const NOTIFICATION_STATUSES = [
  "UNREAD",
  "READ",
  "PROCESSED",
  "DELETED",
] as const;
export const OA_ANNOUNCEMENT_STATUSES = [
  "DRAFT",
  "PUBLISHED",
  "ARCHIVED",
] as const;
export type NotificationStatus = (typeof NOTIFICATION_STATUSES)[number];
export type OaAnnouncementStatus = (typeof OA_ANNOUNCEMENT_STATUSES)[number];

export function normalizeNotificationStatus(value: string): NotificationStatus {
  if (!NOTIFICATION_STATUSES.includes(value as NotificationStatus)) {
    throw new Error(`Unknown notification status: ${value}`);
  }
  return value as NotificationStatus;
}

export function normalizeOaAnnouncementStatus(
  value: string,
): OaAnnouncementStatus {
  if (!OA_ANNOUNCEMENT_STATUSES.includes(value as OaAnnouncementStatus)) {
    throw new Error(`Unknown OA announcement status: ${value}`);
  }
  return value as OaAnnouncementStatus;
}
```

`StatusTag.vue` 增加 `notification` 与 `oa-announcement` 域及对应 labelKey/type；i18n 增加 `notifications.*` 与 `announcements.*` 全部键。

- [ ] **Step 6: 运行测试与静态检查**

```bash
npm --prefix miniapp run test:run -- tests/unit/rich-text.test.ts
npm --prefix miniapp run typecheck
npm --prefix miniapp run lint
```

Expected: PASS。

- [ ] **Step 7: 提交**

```bash
git add miniapp/package.json miniapp/package-lock.json miniapp/src/shared/api/contracts.ts miniapp/src/shared/trade.ts miniapp/src/shared/ui/StatusTag.vue miniapp/src/shared/i18n/zh-CN.ts miniapp/src/shared/i18n/en-US.ts miniapp/src/shared/utils/rich-text.ts miniapp/src/shared/ui/SafeRichText.vue miniapp/tests/unit/rich-text.test.ts
git commit -m "feat(miniapp): 增加消息契约与安全富文本组件"
```

---

### Task 3: 通知与公告 service、composable

**Files:**

- Create: `miniapp/src/features/notifications/types.ts`
- Create: `miniapp/src/features/notifications/services/notifications.ts`
- Create: `miniapp/src/features/notifications/services/announcements.ts`
- Create: `miniapp/src/features/notifications/composables/useNotifications.ts`
- Create: `miniapp/src/features/notifications/composables/useAnnouncements.ts`
- Create: `miniapp/src/features/notifications/composables/useNotificationCenter.ts`
- Create: `miniapp/src/features/notifications/index.ts`
- Test: `miniapp/tests/unit/notification-service.test.ts`
- Test: `miniapp/tests/unit/announcement-service.test.ts`
- Test: `miniapp/tests/unit/use-notifications.test.ts`

**Interfaces:**

- Consumes: Task 2 路径常量、状态类型、`apiClient`。
- Produces: `notificationService.list/detail/unreadCount/markRead/batchMarkRead/markAllRead/delete`；`announcementService.list/detail`；三个 composable。

- [ ] **Step 1: 写通知 service 失败测试**

```ts
import { beforeEach, describe, expect, it, vi } from "vitest";

const {
  get,
  post,
  delete: deleteRequest,
} = vi.hoisted(() => ({
  get: vi.fn(),
  post: vi.fn(),
  delete: vi.fn(),
}));
vi.mock("../../src/shared/api/client", () => ({
  apiClient: { get, post, delete: deleteRequest },
}));

import {
  NOTIFICATIONS_PATH,
  NOTIFICATION_DETAIL_PATH,
} from "../../src/shared/api/contracts";
import { notificationService } from "../../src/features/notifications/services/notifications";

const notification = {
  id: 1,
  user_id: 2,
  notification_type: "SYSTEM",
  title: "title",
  content: "content",
  priority: "NORMAL",
  status: "UNREAD",
  business_type: null,
  business_id: null,
  action_url: null,
  sender_id: null,
  sender_name: null,
  read_at: null,
  processed_at: null,
  created_at: "2026-11-30T00:00:00Z",
  updated_at: "2026-11-30T00:00:00Z",
};

describe("notificationService", () => {
  beforeEach(() => vi.clearAllMocks());

  it("parses the real list pagination exception", async () => {
    get.mockResolvedValue({
      list: [notification],
      total: 1,
      page: 1,
      page_size: 20,
    });
    await expect(
      notificationService.list({ page: 1, page_size: 20 }),
    ).resolves.toEqual({
      items: [notification],
      total: 1,
      page: 1,
      page_size: 20,
    });
    expect(get).toHaveBeenCalledWith(NOTIFICATIONS_PATH, {
      page: 1,
      page_size: 20,
    });
  });

  it("rejects lowercase status tokens", async () => {
    get.mockResolvedValue({ ...notification, status: "unread" });
    await expect(notificationService.detail(1)).rejects.toMatchObject({
      code: "INVALID_RESPONSE",
    });
  });

  it("uses the nested read endpoint", async () => {
    post.mockResolvedValue(null);
    await notificationService.markRead(1);
    expect(post).toHaveBeenCalledWith(
      `${NOTIFICATION_DETAIL_PATH}/read`,
      undefined,
      { pathParams: { id: 1 } },
    );
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/notification-service.test.ts`

Expected: FAIL，service 不存在。

- [ ] **Step 3: 实现 types 与 service**

`types.ts` 必须包含：

```ts
export const notificationSchema = z.strictObject({
  id: z.number().int().positive(),
  user_id: z.number().int().positive(),
  notification_type: z.enum(["INTERNAL", "EMAIL", "SMS", "SYSTEM", "WEBHOOK"]),
  title: z.string(),
  content: z.string(),
  priority: z.enum(["LOW", "NORMAL", "HIGH", "URGENT"]),
  status: z.enum(["UNREAD", "READ", "PROCESSED", "DELETED"]),
  business_type: z.string().nullable(),
  business_id: z.number().int().safe().nullable(),
  action_url: z.string().nullable(),
  sender_id: z.number().int().positive().nullable(),
  sender_name: z.string().nullable(),
  read_at: z.string().nullable(),
  processed_at: z.string().nullable(),
  created_at: z.string(),
  updated_at: z.string(),
});
export type Notification = z.infer<typeof notificationSchema>;
```

`notifications.ts`：

```ts
const pageSchema = z.strictObject({
  list: z.array(notificationSchema),
  total: z.number().int().nonnegative(),
  page: z.number().int().positive(),
  page_size: z.number().int().positive(),
});

export const notificationService = {
  async list(query: NotificationListQuery) {
    const value = await apiClient.get<unknown>(NOTIFICATIONS_PATH, {
      ...query,
    });
    const page = parse(pageSchema, value, NOTIFICATIONS_PATH);
    return {
      items: page.list,
      total: page.total,
      page: page.page,
      page_size: page.page_size,
    };
  },
  async detail(id: number) {
    requireId(id);
    return parse(
      notificationSchema,
      await apiClient.get<unknown>(NOTIFICATION_DETAIL_PATH, undefined, {
        pathParams: { id },
      }),
      NOTIFICATION_DETAIL_PATH,
    );
  },
  async unreadCount() {
    return parse(
      z.number().int().nonnegative(),
      await apiClient.get<unknown>(NOTIFICATION_UNREAD_COUNT_PATH),
      NOTIFICATION_UNREAD_COUNT_PATH,
    );
  },
  async markRead(id: number) {
    requireId(id);
    await apiClient.post<unknown>(NOTIFICATION_READ_PATH, undefined, {
      pathParams: { id },
    });
  },
  async batchMarkRead(ids: number[]) {
    if (ids.length === 0) return 0;
    return parse(
      z.number().int().nonnegative(),
      await apiClient.post<unknown>(NOTIFICATION_BATCH_READ_PATH, { ids }),
      NOTIFICATION_BATCH_READ_PATH,
    );
  },
  async markAllRead() {
    return parse(
      z.number().int().nonnegative(),
      await apiClient.post<unknown>(NOTIFICATION_READ_ALL_PATH),
      NOTIFICATION_READ_ALL_PATH,
    );
  },
  async delete(id: number) {
    requireId(id);
    await apiClient.delete<unknown>(NOTIFICATION_DETAIL_PATH, undefined, {
      pathParams: { id },
    });
  },
};
```

`announcements.ts` 使用 `items` 分页与 `oaAnnouncementSchema`，字段逐项对齐 `backend/src/models/oa_announcement.rs`。

- [ ] **Step 4: 写公告 service 测试并实现**

测试必须覆盖：

```ts
it("uses items pagination for announcements", async () => {
  get.mockResolvedValue({
    items: [announcement],
    total: 1,
    page: 1,
    page_size: 20,
  });
  await expect(
    announcementService.list({ page: 1, page_size: 20 }),
  ).resolves.toEqual({
    items: [announcement],
    total: 1,
    page: 1,
    page_size: 20,
  });
});

it("rejects draft announcements for the reader model", async () => {
  get.mockResolvedValue({ ...announcement, status: "DRAFT" });
  await expect(announcementService.detail(1)).rejects.toMatchObject({
    code: "INVALID_RESPONSE",
  });
});
```

- [ ] **Step 5: 实现 composable**

`useNotifications` 必须提供：

```ts
return {
  items,
  total,
  page,
  pageSize,
  status,
  message,
  filters,
  loading,
  hasMore,
  load,
  loadMore,
  markRead,
  remove,
};
```

`useAnnouncements` 同样提供 `items/total/page/pageSize/status/message/filters/loading/hasMore/load/loadMore`。

`useNotificationCenter` 并行读取 `unreadCount`、通知第一页、公告第一页，暴露：

```ts
return {
  unreadCount,
  notifications,
  announcements,
  status,
  message,
  refresh,
  onNotificationChanged,
};
```

所有失败显式记录 `logger.error`，不得清空成假空态。

- [ ] **Step 6: 运行测试与静态检查**

```bash
npm --prefix miniapp run test:run -- tests/unit/notification-service.test.ts tests/unit/announcement-service.test.ts tests/unit/use-notifications.test.ts
npm --prefix miniapp run typecheck
npm --prefix miniapp run lint
```

Expected: PASS。

- [ ] **Step 7: 提交**

```bash
git add miniapp/src/features/notifications miniapp/tests/unit/notification-service.test.ts miniapp/tests/unit/announcement-service.test.ts miniapp/tests/unit/use-notifications.test.ts
git commit -m "feat(miniapp): 增加消息与公告真实数据服务"
```

---

### Task 4: 三页 UI、工作台入口与导航

**Files:**

- Create: `miniapp/src/features/notifications/components/NotificationCard.vue`
- Create: `miniapp/src/features/notifications/components/AnnouncementCard.vue`
- Create: `miniapp/src/features/notifications/pages/center/index.vue`
- Create: `miniapp/src/features/notifications/pages/list/index.vue`
- Create: `miniapp/src/features/notifications/pages/detail/index.vue`
- Modify: `miniapp/src/features/workspace/pages/index/index.vue`
- Modify: `miniapp/src/pages.json`
- Test: `miniapp/tests/unit/notification-page.test.ts`

**Interfaces:**

- Consumes: Task 3 service/composable、Task 2 `SafeRichText`/`StatusTag`。
- Produces: `/features/notifications/pages/center/index`、`/features/notifications/pages/list/index?kind=`、`/features/notifications/pages/detail/index?kind=&id=`。

- [ ] **Step 1: 写页面失败测试**

```ts
import { flushPromises, mount } from "@vue/test-utils";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { list, detail, unreadCount, session, navigateTo } = vi.hoisted(() => ({
  list: vi.fn(),
  detail: vi.fn(),
  unreadCount: vi.fn(),
  navigateTo: vi.fn(),
  session: { can: vi.fn(() => true) },
}));
vi.mock("@dcloudio/uni-app", () => ({
  onLoad: (callback: (query: Record<string, string>) => void) =>
    callback({ kind: "notification", id: "1" }),
  onReachBottom: vi.fn(),
}));
vi.stubGlobal("uni", { navigateTo });
vi.mock("../../src/features/auth/stores/session", () => ({
  useSessionStore: () => session,
}));
vi.mock("../../src/features/notifications/services/notifications", () => ({
  notificationService: { list, detail, unreadCount },
}));
vi.mock("../../src/features/notifications/services/announcements", () => ({
  announcementService: { list: vi.fn(), detail: vi.fn() },
}));

import NotificationCenterPage from "../../src/features/notifications/pages/center/index.vue";
import NotificationDetailPage from "../../src/features/notifications/pages/detail/index.vue";

const global = {
  stubs: {
    ListPageTemplate: {
      template:
        '<div><slot name="filter" /><slot /><slot name="footer" /></div>',
    },
    DetailPageTemplate: {
      template: '<div><slot /><slot name="footer" /></div>',
    },
    StateView: {
      props: ["status", "message"],
      template: "<div><slot /></div>",
    },
    StatusTag: true,
    SafeRichText: true,
    WButton: { template: "<button><slot /></button>" },
  },
};

describe("notification pages", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    list.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 });
    detail.mockResolvedValue({
      id: 1,
      title: "notice",
      content: "body",
      status: "READ",
    });
    unreadCount.mockResolvedValue(0);
  });

  it("renders the center and navigates to the real detail route", async () => {
    const wrapper = mount(NotificationCenterPage, { global });
    await flushPromises();
    expect(wrapper.text()).toContain("消息中心");
    expect(navigateTo).toHaveBeenCalledWith({
      url: "/features/notifications/pages/detail/index?kind=notification&id=1",
    });
  });

  it("hides the announcement tab without oa permission", async () => {
    session.can.mockReturnValue(false);
    const wrapper = mount(NotificationCenterPage, { global });
    await flushPromises();
    expect(wrapper.text()).not.toContain("公告");
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/notification-page.test.ts`

Expected: FAIL，页面不存在。

- [ ] **Step 3: 实现卡片与三页**

`NotificationCard.vue` 展示标题、时间、状态、业务类型；已读/删除按钮由 `PermissionButton` 控制。

`AnnouncementCard.vue` 展示标题、类型、发布日期、置顶与摘要；不提供管理动作。

`center/index.vue`：

```vue
<ListPageTemplate>
  <template #filter>
    <view class="notifications__header">
      <text>{{ t('notifications.title') }}</text>
      <text v-if="unreadCount > 0">{{ unreadCount }}</text>
    </view>
    <view class="notifications__tabs">
      <view :class="{ active: activeTab === 'notification' }" @click="activeTab = 'notification'">
        {{ t('notifications.tab') }}
      </view>
      <view
        v-if="session.can('oa-announcements:read')"
        :class="{ active: activeTab === 'announcement' }"
        @click="activeTab = 'announcement'"
      >
        {{ t('announcements.tab') }}
      </view>
    </view>
  </template>

  <StateView :status="status" :message="message" :retry="refresh">
    <view v-if="activeTab === 'notification'" class="notifications__list">
      <NotificationCard
        v-for="item in notifications"
        :key="item.id"
        :item="item"
        @open="openNotification"
      />
    </view>
    <view v-else class="notifications__list">
      <AnnouncementCard
        v-for="item in announcements"
        :key="item.id"
        :item="item"
        @open="openAnnouncement"
      />
    </view>
  </StateView>
</ListPageTemplate>
```

`list/index.vue` 根据 `kind` 选择 composable，使用 `onReachBottom` 分页；通知筛选变化后重置到第一页。

`detail/index.vue` 根据 `kind` 调用 service；通知详情成功后 `uni.$emit('notifications:changed')`；公告内容使用 `SafeRichText`。

- [ ] **Step 4: 接入工作台与 pages.json**

工作台新增：

```vue
<view
  class="workspace__entry"
  data-test="workspace-notifications"
  @click="openNotifications"
>
  <text>{{ t('notifications.title') }}</text>
  <text v-if="unreadCount > 0">{{ unreadCount }}</text>
</view>
```

`openNotifications` 跳转 `/features/notifications/pages/center/index`。工作台 `onShow` 读取未读数，监听 `notifications:changed` 后刷新。

`pages.json` 注册：

```json
{ "path": "features/notifications/pages/center/index", "style": { "navigationBarTitleText": "消息中心" } },
{ "path": "features/notifications/pages/list/index", "style": { "navigationBarTitleText": "消息列表" } },
{ "path": "features/notifications/pages/detail/index", "style": { "navigationBarTitleText": "消息详情" } }
```

- [ ] **Step 5: 运行测试与静态检查**

```bash
npm --prefix miniapp run test:run -- tests/unit/notification-page.test.ts
npm --prefix miniapp run typecheck
npm --prefix miniapp run lint
node scripts/ci/miniapp-check-pages.mjs miniapp/src
```

Expected: PASS，`declared` 增加 3，`missing=0`。

- [ ] **Step 6: 提交**

```bash
git add miniapp/src/features/notifications miniapp/src/features/workspace/pages/index/index.vue miniapp/src/pages.json miniapp/tests/unit/notification-page.test.ts
git commit -m "feat(miniapp): 实现消息中心列表与详情页面"
```

---

### Task 5: 本机运行时验收与交付记录

**Files:**

- Create: `miniapp/tests/e2e/notifications.spec.ts`
- Modify: `docs/plans/miniapp-phase1-acceptance.md`
- Modify: `docs/superpowers/specs/2026-11-30-miniapp-phase3-notifications-design.md`（仅追加验收证据，不改设计）
- Create: `E:/tmp/pr-phase3-notifications-body.md`（仓库外 PR 正文源）

**Interfaces:**

- Consumes: Task 1–4 代码与测试。
- Produces: 本机 MCP 证据、PR 正文、阶段 3 进度记录。

- [ ] **Step 1: 写运行时用例**

`notifications.spec.ts` 使用真实后端与 PostgreSQL，覆盖：

1. 密码登录后进入消息中心，未读数与列表一致。
2. 打开未读通知后详情自动已读，返回中心角标递减。
3. 删除通知后列表不再出现，未读数不增加。
4. 无 `oa-announcements:read` 角色看不到公告 tab。
5. 普通读者请求草稿公告详情返回 404。
6. `ALL/DEPT/ROLE/CUSTOM` 至少各一条可见性断言。

禁止 `page.route`、`wx.request` mock 和共享状态“恰好一行”假设。

- [ ] **Step 2: 运行本机 MCP 验收**

使用本机已登录微信开发者工具 MCP：

1. `check_wechatide_status` 断言 `loginExpired=false`。
2. 打开真实 `miniapp/dist/build/mp-weixin`。
3. 断言 currentPage/pageStack、WXML、截图、真实 `wx.login` code。
4. 真实后端可用时执行 Task 5 Step 1 的运行时用例并保存脱敏证据。
5. 后端不可用时只记录页面与登录态证据，不宣称完整业务 E2E 通过。

- [ ] **Step 3: 运行完整静态门**

```bash
rm -f miniapp/src/manifest.json
MINIAPP_SKIP_INSTALL=1 npm --prefix miniapp run check:static
node frontend/scripts/route-snapshot.mjs --check
cargo fmt --all --check
```

Expected: `MINIAPP_STATIC_GREEN`、路由快照逐字节一致、Rust 格式通过。

- [ ] **Step 4: 更新验收记录**

在 `miniapp-phase1-acceptance.md` 追加阶段 3 消息/通知证据：规格、计划、提交、测试数、契约数、页面数、包体积、本机 MCP 证据、未完成项。总体状态继续按真实验收结论登记，不因本切片完成而宣称阶段 3/4 完成。

- [ ] **Step 5: 提交**

```bash
git add miniapp/tests/e2e/notifications.spec.ts docs/plans/miniapp-phase1-acceptance.md docs/superpowers/specs/2026-11-30-miniapp-phase3-notifications-design.md
git commit -m "test(miniapp): 补齐消息通知运行时验收证据"
```

- [ ] **Step 6: 推送并创建 PR**

推送前核对分支 `feat/miniapp-phase3-notifications` 与远端 head；PR 正文必须包含完整 head SHA、CI run、本机证据和剩余阻断。全绿且用户授权后才合并。

---

## 后续阶段连续执行顺序

本切片合并后，按以下顺序继续，每个域先落规格与计划，再实现与验收：

1. 数据中心只读切片。
2. 需求全域：先补后端 ask/demand 领域模型、状态机与契约。
3. 营销域。
4. 个人中心族：个人、设置、子账号、钱包、收藏、设备。
5. 搜索与注册。
6. 阶段 4：195 页对照、权限矩阵、异常态、包体积、性能、安全、全量运行时与真机验收。

后续域遇到必须由产品裁定的业务口径时，暂停该域并记录证据；其余域继续推进，不用等待代替决策。
