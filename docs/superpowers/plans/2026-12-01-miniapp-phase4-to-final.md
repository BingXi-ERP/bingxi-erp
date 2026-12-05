# 小程序阶段 4 至阶段末总实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在阶段 1/2 和消息通知切片之后，一次性完成剩余业务域迁移与阶段 4 全量验收；本计划覆盖阶段 4 到阶段末的全部未完成工作，明确排除旧小程序下线。

**Architecture:** 沿用 `miniapp/src/features/<domain> + shared` 模块化单体：每个业务域以页面 → composable → service → `shared/api` → `uni.request` 为唯一链路，后端只做 `/api/v1/erp` 增量扩展。按“搜索 → 数据中心 → 需求 → 注册 → 个人中心族 → 设置 → 设备 → 营销 → 全量验收”的顺序推进，先读态后写态，字段/权限/状态口径逐域收口。

**Tech Stack:** uni-app、Vue 3、TypeScript、Wot Design Uni、Zod、Vitest、miniprogram-automator、Rust/Axum/SeaORM/PostgreSQL、GitHub Actions。

**Spec:** `docs/superpowers/specs/2026-11-27-miniapp-rebuild-design.md`

## Global Constraints

- 阶段 3 剩余域依据设计规格 `docs/superpowers/specs/2026-11-27-miniapp-rebuild-design.md:371-375`：需求、数据中心、营销、个人中心、设置、设备、搜索、注册等。
- 本计划排除：下线旧 `miniprogram/`、删除旧静态门、删除旧发布入口；这些不在本计划范围。
- 消息通知切片（PR #1418）视为已完成输入，不重复规划，但其安全与契约约束继续生效。
- 后端只允许 `/api/v1/erp` 增量扩展；禁止恢复 `/app-api`、`/oauth-api` 或旧 `content/pageNo/totalPage`。
- 分页只接受 `{items,total,page,page_size}`；已登记例外必须逐端点在 schema 中显式建模，不许兜底探测。
- 响应键名以实体/DTO/handler 为准；状态 token 逐字符匹配 `backend/src/models/status/*`，中文业务词表禁止英文化。
- 权限由 URL 段派生，无权限入口不渲染；403 区分权限拒绝与 CSRF；未知状态、缺键、错类型显式失败。
- 禁止 mock、route 拦截、假数据、空数组兜底、静默失败、跳过用例和放宽断言蒙绿。
- PR CI 只跑 `miniapp-checks.yml` 与 `miniapp-windows-build.yml`；登录依赖运行时只在本机已登录微信开发者工具 MCP 验收。
- 195 页验收台账是静态盘点，不等同功能验收；逐页确认可达、权限、数据真实、操作成功、异常可恢复。
- 主包与分包均 ≤ 2048KB；总包按仓库约定上限；所有新增依赖需重新量测。
- 新文案中英双语齐全；`.vue/.ts` 禁止新增裸中文业务文案。
- 每项修复一个 commit，Conventional Commits 且 scope 必填；显式路径暂存；推送和 PR 需当轮明确授权。

---

### Task 1: 共享能力补齐与全局契约基线

**Files:**

- Modify: `miniapp/src/shared/api/contracts.ts`
- Modify: `miniapp/src/shared/api/client.ts`
- Modify: `miniapp/src/shared/trade.ts`
- Modify: `miniapp/src/shared/ui/templates/ListPageTemplate.vue`
- Modify: `miniapp/src/shared/ui/templates/DetailPageTemplate.vue`
- Modify: `miniapp/src/shared/ui/templates/FormPageTemplate.vue`
- Create: `miniapp/src/shared/components/RemoteSelect.vue`
- Create: `miniapp/src/shared/components/FieldGroup.vue`
- Create: `miniapp/src/shared/components/ChartPanel.vue`
- Create: `miniapp/src/shared/components/UploadField.vue`
- Create: `miniapp/src/shared/components/PaginationBar.vue`
- Modify: `miniapp/src/shared/i18n/zh-CN.ts`
- Modify: `miniapp/src/shared/i18n/en-US.ts`
- Test: `miniapp/tests/unit/shared-components.test.ts`
- Test: `miniapp/tests/unit/shared-contract-baseline.test.ts`

**Interfaces:**

- Consumes: 阶段 1/2 已有 `apiClient`、权限、状态标签、页面模板、i18n 字典。
- Produces: 后续所有域复用的 `RemoteSelect`、`FieldGroup`、`ChartPanel`、`UploadField`、`PaginationBar`；统一分页与状态解析基线。

- [ ] **Step 1: 写共享组件失败测试**

```ts
import { mount } from "@vue/test-utils";
import { describe, expect, it, vi } from "vitest";
import RemoteSelect from "../../src/shared/components/RemoteSelect.vue";

describe("RemoteSelect", () => {
  it("loads options through an injected async loader and emits the selected id", async () => {
    const loader = vi.fn().mockResolvedValue([{ id: 1, label: "供应商 A" }]);
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: null },
    });
    await wrapper.vm.$nextTick();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(loader).toHaveBeenCalled();
    await wrapper.get('[data-test="option-1"]').trigger("click");
    expect(wrapper.emitted("update:modelValue")?.[0]).toEqual([1]);
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/shared-components.test.ts`

Expected: FAIL，组件不存在。

- [ ] **Step 3: 实现共享组件**

按现有 Wot 封装方式实现：

```vue
<script setup lang="ts">
import { ref, watch } from "vue";

const props = defineProps<{
  loader: (keyword: string) => Promise<Array<{ id: number; label: string }>>;
  modelValue: number | null;
}>();
const emit = defineEmits<{ "update:modelValue": [number | null] }>();
const keyword = ref("");
const options = ref<Array<{ id: number; label: string }>>([]);
const loading = ref(false);
const error = ref("");

async function load() {
  loading.value = true;
  error.value = "";
  try {
    options.value = await props.loader(keyword.value);
  } catch {
    options.value = [];
    error.value = "remoteSelect.loadFailed";
  } finally {
    loading.value = false;
  }
}
watch(keyword, load);
</script>
```

`FieldGroup` 仅排版与校验展示；`ChartPanel` 只接收已净化数据，不直接调用 BI 接口；`UploadField` 只接收上传 service 回调；`PaginationBar` 使用 `page/page_size`。

- [ ] **Step 4: 固化契约基线测试**

```ts
it("exposes only /api/v1/erp paths in shared contracts", () => {
  const source = readFileSync("src/shared/api/contracts.ts", "utf8");
  expect(source).not.toMatch(/['"`]\/(?:app-api|oauth-api)\//);
  expect(source).toContain("API_BASE_PATH = '/api/v1/erp'");
});
```

- [ ] **Step 5: 运行检查并提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/shared-components.test.ts tests/unit/shared-contract-baseline.test.ts
npm --prefix miniapp run typecheck
npm --prefix miniapp run lint
git add miniapp/src/shared miniapp/tests/unit/shared-components.test.ts miniapp/tests/unit/shared-contract-baseline.test.ts
git commit -m "feat(miniapp): 补齐阶段4共享组件与契约基线"
```

---

### Task 2: 搜索与搜索记录域

**Files:**

- Create: `miniapp/src/features/search/index.ts`
- Create: `miniapp/src/features/search/types.ts`
- Create: `miniapp/src/features/search/services/search.ts`
- Create: `miniapp/src/features/search/composables/useSearch.ts`
- Create: `miniapp/src/features/search/pages/index/index.vue`
- Create: `miniapp/src/features/search/pages/image/index.vue`
- Create: `miniapp/src/features/search/pages/result/index.vue`
- Create: `miniapp/src/features/search/pages/records/index.vue`
- Modify: `miniapp/src/shared/api/contracts.ts`
- Modify: `miniapp/src/pages.json`
- Test: `miniapp/tests/unit/search-service.test.ts`
- Test: `miniapp/tests/unit/search-page.test.ts`

**Interfaces:**

- Consumes: 已有 `/search/{products,customers,sales-orders,doc-types}`；DTO 使用 `from/size`，不是 `page/page_size`。
- Produces: `searchService.products/customers/salesOrders/docTypes`；搜索页与结果页。

- [ ] **Step 1: 写 service 失败测试**

```ts
it("uses the real search envelope from/size instead of inventing page keys", async () => {
  get.mockResolvedValue({
    items: [{ id: 1, name: "坯布" }],
    total: 1,
    from: 0,
    size: 20,
  });
  await expect(
    searchService.products({ keyword: "坯布", from: 0, size: 20 }),
  ).resolves.toEqual({
    items: [{ id: 1, name: "坯布" }],
    total: 1,
    from: 0,
    size: 20,
  });
  expect(get).toHaveBeenCalledWith("/api/v1/erp/search/products", {
    keyword: "坯布",
    from: 0,
    size: 20,
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/search-service.test.ts`

Expected: FAIL，service 不存在。

- [ ] **Step 3: 实现搜索 service 与页面**

Zod 严格解析 `items/total/from/size`；未知类型显式抛错。图片搜索必须先由后端上传/识别端点返回结构化结果；无端点时页面显式显示不可用并记录日志，不写假入口。

- [ ] **Step 4: 页面测试**

覆盖关键词搜索、空结果、失败重试、点击结果跳真实详情、图片搜索无后端能力时不渲染假按钮。

- [ ] **Step 5: 静态检查并提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/search-service.test.ts tests/unit/search-page.test.ts
npm --prefix miniapp run contract:check
git add miniapp/src/features/search miniapp/src/shared/api/contracts.ts miniapp/src/pages.json miniapp/tests/unit/search-service.test.ts miniapp/tests/unit/search-page.test.ts
git commit -m "feat(miniapp): 迁移搜索与搜索记录域"
```

---

### Task 3: 数据中心只读域

**Files:**

- Create: `miniapp/src/features/data-center/index.ts`
- Create: `miniapp/src/features/data-center/types.ts`
- Create: `miniapp/src/features/data-center/services/dataCenter.ts`
- Create: `miniapp/src/features/data-center/composables/useDataCenter.ts`
- Create: `miniapp/src/features/data-center/pages/index/index.vue`
- Create: `miniapp/src/features/data-center/pages/ranking/index.vue`
- Modify: `miniapp/src/shared/api/contracts.ts`
- Modify: `miniapp/src/pages.json`
- Test: `miniapp/tests/unit/data-center-service.test.ts`
- Test: `miniapp/tests/unit/data-center-page.test.ts`

**Interfaces:**

- Consumes: 已有 `bi/sales/*`、`page-view/stats/by-day`、`color-cards/statistics/daily`、`dashboard/*`。
- Produces: `dataCenterService.sales/overview/pageViews/colorCardDaily/ranking`；只读图表页面。

- [ ] **Step 1: 写失败测试**

```ts
it("rejects BI payloads with numeric Decimal fields", async () => {
  get.mockResolvedValue({ total_sales: 1234.56 });
  await expect(dataCenterService.overview()).rejects.toMatchObject({
    code: "INVALID_RESPONSE",
  });
});
```

- [ ] **Step 2: 运行测试确认失败**

Run: `npm --prefix miniapp run test:run -- tests/unit/data-center-service.test.ts`

Expected: FAIL，service 不存在。

- [ ] **Step 3: 实现 schema 与页面**

所有金额字段必须是字符串；BI 嵌套信封逐层解析；无 `page/page_size` 的聚合端点按真实响应建模，不伪造分页。

- [ ] **Step 4: 页面测试**

覆盖加载、空数据、字段缺失、金额格式化、图表无数据提示；不引入 ECharts 前先用 `ChartPanel` 的表格化只读展示，避免新增大依赖。

- [ ] **Step 5: 静态检查并提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/data-center-service.test.ts tests/unit/data-center-page.test.ts
npm --prefix miniapp run typecheck
git add miniapp/src/features/data-center miniapp/src/shared/api/contracts.ts miniapp/src/pages.json miniapp/tests/unit/data-center-service.test.ts miniapp/tests/unit/data-center-page.test.ts
git commit -m "feat(miniapp): 迁移数据中心只读域"
```

---

### Task 4: 需求域后端契约与页面

**Files:**

- Create: `backend/src/routes/demands.rs`
- Create: `backend/src/handlers/demand_handler.rs`
- Create: `backend/src/services/demand_service.rs`
- Create: `backend/src/models/status/demand.rs`
- Modify: `backend/src/routes/mod.rs`
- Create: `backend/tests/contract_demand_flow_test.rs`
- Create: `miniapp/src/features/demands/**`
- Create: `miniapp/tests/unit/demand-service.test.ts`
- Create: `miniapp/tests/unit/demand-page.test.ts`

**Interfaces:**

- Consumes: 旧 `/app-api/goods/ask/*`、`order/askOrder/create`、`addressee/pageList` 仅作业务字段参考，不得调用旧路径。
- Produces: `/api/v1/erp/demands`、`/api/v1/erp/demand-orders`、`/api/v1/erp/addressees`；需求状态词表与权限键。

- [ ] **Step 1: 写后端契约测试**

```rust
#[test]
fn demand_routes_are_registered_under_api_v1_erp_only() {
    let snapshot = std::fs::read_to_string("frontend/scripts/route-snapshot.txt").unwrap();
    assert!(snapshot.contains("/api/v1/erp/demands"));
    assert!(snapshot.contains("/api/v1/erp/demand-orders"));
    assert!(snapshot.contains("/api/v1/erp/addressees"));
    assert!(!snapshot.contains("/app-api/goods/ask"));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `node frontend/scripts/route-snapshot.mjs --check`

Expected: FAIL，新路由未注册。

- [ ] **Step 3: 实现后端真实端点**

状态词表由 `backend/src/models/status/demand.rs` 定义并写入；列表统一 `PaginatedResponse`；单据号由 `DocumentNumberGenerator` 生成；权限键按 URL 段派生并写入 init_service 矩阵；所有写操作带审计与数据范围。

- [ ] **Step 4: 实现小程序需求域**

页面 17 个按旧域聚类为：我的需求、需求详情、搜索需求、需求订单、需求广场；每个页面严格 Zod 解析，未知状态抛错，无假入口。

- [ ] **Step 5: 测试与提交**

```bash
node frontend/scripts/route-snapshot.mjs --write
node frontend/scripts/route-snapshot.mjs --check
npm --prefix miniapp run test:run -- tests/unit/demand-service.test.ts tests/unit/demand-page.test.ts
git add backend miniapp frontend/scripts/route-snapshot.txt
git commit -m "feat(demand): 增加真实需求域端点并迁移小程序页面"
```

---

### Task 5: 注册、商家资料与企业身份域

**Files:**

- Create: `backend/src/routes/shop_applications.rs`
- Create: `backend/src/handlers/shop_application_handler.rs`
- Create: `backend/src/services/shop_application_service.rs`
- Create: `miniapp/src/features/registration/**`
- Create: `backend/tests/contract_shop_application_test.rs`
- Create: `miniapp/tests/unit/registration-service.test.ts`
- Create: `miniapp/tests/unit/registration-page.test.ts`

**Interfaces:**

- Consumes: 已有 `users POST`、`company-profile/full`；旧 openShopV2/applyTwo/marketplace/fabricExpert 仅作字段参考。
- Produces: `/api/v1/erp/shop-applications`、`/api/v1/erp/marketplaces`、`/api/v1/erp/fabric-expert-applications`；注册状态词表。

- [ ] **Step 1: 写真实契约测试**

```rust
#[test]
fn shop_application_status_and_permissions_are_explicit() {
    let snapshot = std::fs::read_to_string("frontend/scripts/route-snapshot.txt").unwrap();
    assert!(snapshot.contains("/api/v1/erp/shop-applications"));
    assert!(snapshot.contains("/api/v1/erp/fabric-expert-applications"));
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: `node frontend/scripts/route-snapshot.mjs --check`

Expected: FAIL。

- [ ] **Step 3: 实现后端与页面**

注册流程不得自动赋管理员角色；审核状态写入方唯一；附件走真实上传端点；企业资料复用 `company-profile/full` 的真实字段，不补假字段。

- [ ] **Step 4: 测试与提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/registration-service.test.ts tests/unit/registration-page.test.ts
git add backend miniapp frontend/scripts/route-snapshot.txt
git commit -m "feat(registration): 增加真实注册与企业身份链路"
```

---

### Task 6: 个人中心族与设置域

**Files:**

- Create: `backend/src/routes/bank_accounts.rs`
- Create: `backend/src/routes/favorites.rs`
- Create: `backend/src/routes/invitations.rs`
- Create: `backend/src/routes/sub_accounts.rs`
- Create: `miniapp/src/features/personal/**`
- Create: `miniapp/src/features/settings/**`
- Create: `miniapp/tests/unit/personal-service.test.ts`
- Create: `miniapp/tests/unit/settings-page.test.ts`
- Test: `backend/tests/contract_personal_scope_test.rs`

**Interfaces:**

- Consumes: 已有 `user/profile`、`users`、`roles`、`auth/me`、`company-profile/full`；旧 bankAccount/subAccount/favorite/invite 仅作字段参考。
- Produces: 银行账户、收藏、邀请码、子账号、微信绑定/手机号变更真实端点；个人中心 32 页与设置 12 页。

- [ ] **Step 1: 写数据范围失败测试**

```rust
#[test]
fn personal_endpoints_are_owner_scoped() {
    // 用真实 PostgreSQL 夹具种两个用户，断言 A 不能读 B 的银行账号/收藏/邀请码/子账号。
}
```

- [ ] **Step 2: 运行测试确认失败**

Run: 远程 CI `cargo test --test contract_personal_scope_test`；本地只做 `cargo fmt --check` 与源码核对。

Expected: FAIL，端点未实现。

- [ ] **Step 3: 实现后端与页面**

所有个人资源以 `auth.user_id` 为归属；手机号变更和微信绑定必须沿用现有 2FA/安全约束；无后端能力的教学/职位等旧页面只迁移可达说明，不做假表单。

- [ ] **Step 4: 测试与提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/personal-service.test.ts tests/unit/settings-page.test.ts
git add backend miniapp frontend/scripts/route-snapshot.txt
git commit -m "feat(personal): 增加个人中心与设置真实链路"
```

---

### Task 7: 设备与打印设置域

**Files:**

- Create: `backend/src/routes/printer_settings.rs`
- Create: `miniapp/src/features/devices/**`
- Modify: `miniapp/src/features/printing/**`
- Test: `backend/tests/contract_printer_settings_test.rs`
- Test: `miniapp/tests/unit/device-page.test.ts`

**Interfaces:**

- Consumes: 已有 `device-connections` 七端点、打印任务状态；旧 printer get/save 仅作字段参考。
- Produces: `/api/v1/erp/printer-settings`；设备连接页、连接引导页、打印设置页。

- [ ] **Step 1: 写测试**

```rust
#[test]
fn printer_settings_are_owner_scoped_and_use_real_print_status() {
    // 真实 PostgreSQL 夹具：A 用户不能读 B 用户设置；status 只取 pending/queued/dispatched/succeeded/failed。
}
```

- [ ] **Step 2: 实现后端与页面**

蓝牙/打印设备仍以真机能力为上限；模拟器只验证设置读写与状态，不伪造硬件连接成功。

- [ ] **Step 3: 测试与提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/device-page.test.ts
git add backend miniapp frontend/scripts/route-snapshot.txt
git commit -m "feat(devices): 增加设备连接与打印设置真实链路"
```

---

### Task 8: 营销域

**Files:**

- Create: `backend/src/routes/ads.rs`
- Create: `backend/src/routes/memberships.rs`
- Create: `miniapp/src/features/marketing/**`
- Test: `backend/tests/contract_marketing_test.rs`
- Test: `miniapp/tests/unit/marketing-page.test.ts`

**Interfaces:**

- Consumes: 旧 popupAdvertisement、colorcardreceive/totalList、invite/notice、membership/status 仅作业务字段参考。
- Produces: `/api/v1/erp/ads`、`/api/v1/erp/memberships`、`/api/v1/erp/color-card-receipt-rankings`；营销 5 页。

- [ ] **Step 1: 写测试**

```ts
it("renders only published ads inside the effective date window", async () => {
  get.mockResolvedValue({
    items: [{ id: 1, status: "PUBLISHED" }],
    total: 1,
    page: 1,
    page_size: 20,
  });
  const wrapper = mount(MarketingPage, { global });
  await flushPromises();
  expect(wrapper.text()).toContain("PUBLISHED");
});
```

- [ ] **Step 2: 实现后端与页面**

状态、生效/失效日期由后端写入方决定；前端只消费；草稿/过期广告不渲染。

- [ ] **Step 3: 测试与提交**

```bash
npm --prefix miniapp run test:run -- tests/unit/marketing-page.test.ts
git add backend miniapp frontend/scripts/route-snapshot.txt
git commit -m "feat(marketing): 增加营销与会员真实链路"
```

---

### Task 9: 补货/货盘与台账 7 条 missing 收口

**Files:**

- Create: `miniapp/src/features/restock/**`
- Modify: `backend/src/routes/catalog.rs`
- Modify: `frontend/scripts/route-snapshot.txt`
- Test: `backend/tests/contract_product_dual_segment_test.rs`
- Test: `miniapp/tests/unit/restock-page.test.ts`

**Interfaces:**

- Consumes: 台账 7 条 missing 均为 `/api/v1/erp/products/*/*`；后端当前只有 `/products/{id}`。
- Produces: 双段产品路径的真实语义与页面；补货/货盘 11 页。

- [ ] **Step 1: 写失败测试**

```rust
#[test]
fn product_dual_segment_endpoints_resolve_to_real_routes() {
    let snapshot = std::fs::read_to_string("frontend/scripts/route-snapshot.txt").unwrap();
    for path in ["/api/v1/erp/products/*/*"] {
        assert!(snapshot.contains(path));
    }
}
```

- [ ] **Step 2: 判定真实语义**

逐条核 old `restockPage/web`、`release-cargo-pass`、product-compare 的业务动作，确定双段路径不是误记；若确实无业务语义，更新台账并留证据，不新增假路由。

- [ ] **Step 3: 实现或修正台账**

能映射到真实能力的补后端路由与页面；不能映射的只保留台账说明，禁止造 404 入口。

- [ ] **Step 4: 提交**

```bash
git add backend miniapp frontend/scripts/route-snapshot.txt docs/plans/miniapp-backend-gap-ledger.md
git commit -m "feat(restock): 收口补货域与产品双段路径缺口"
```

---

### Task 10: 195 页功能对照与权限矩阵

**Files:**

- Create: `docs/plans/miniapp-phase4-page-audit.md`
- Create: `miniapp/tests/e2e/195-page-audit.spec.ts`
- Create: `frontend/tests/unit/miniapp-page-coverage.test.ts`
- Modify: `docs/plans/miniapp-phase1-acceptance.md`

**Interfaces:**

- Consumes: 195 页台账、所有已迁移域页面。
- Produces: 每页可达、权限、数据真实、操作成功、异常可恢复的逐页证据。

- [ ] **Step 1: 生成逐页审计模板**

按 `page_path | feature | permission | data_source | action | exception_state | evidence` 七列写入 `miniapp-phase4-page-audit.md`；不得用台账统计替代逐页证据。

- [ ] **Step 2: 写覆盖测试**

```ts
it("every declared miniapp page has an audit row", () => {
  const pages = JSON.parse(
    readFileSync("miniapp/src/pages.json", "utf8"),
  ).pages;
  const audit = readFileSync("docs/plans/miniapp-phase4-page-audit.md", "utf8");
  for (const page of pages) expect(audit).toContain(page.path);
});
```

- [ ] **Step 3: 填证据并提交**

每页必须填写真实证据路径；未验收页面保持 `NOT ACCEPTED`，不得批量标绿。

- [ ] **Step 4: 提交**

```bash
git add docs/plans miniapp/tests/e2e frontend/tests/unit
git commit -m "test(miniapp): 补齐195页功能对照与权限矩阵"
```

---

### Task 11: 异常态、性能、安全与包体积收口

**Files:**

- Modify: `miniapp/src/shared/ui/StateView.vue`
- Modify: `miniapp/src/shared/api/client.ts`
- Create: `miniapp/tests/unit/error-state.test.ts`
- Create: `miniapp/tests/unit/performance-budget.test.ts`
- Create: `docs/plans/miniapp-phase4-security-audit.md`

**Interfaces:**

- Consumes: AppError、权限、状态词表、现有门禁脚本。
- Produces: 全域统一异常态、性能预算记录、安全审计记录。

- [ ] **Step 1: 写异常态测试**

```ts
it.each(["401", "403", "404", "422", "500"])(
  "renders a hard failure state for %s",
  async (code) => {
    // 用 apiClient 注入对应 AppError，断言 StateView 进入 error 且不会显示空态。
  },
);
```

- [ ] **Step 2: 实现并跑预算**

```bash
npm --prefix miniapp run check:static
node frontend/scripts/check-api-envelope.mjs
node frontend/scripts/check-api-paths.mjs
node frontend/scripts/check-contract.mjs
```

- [ ] **Step 3: 安全记录**

记录旧路径/凭据/公网 IP/裸 token 扫描结果、npm/cargo audit 结果、风险接受状态；未签署风险接受不得放行。

- [ ] **Step 4: 提交**

```bash
git add miniapp docs/plans
git commit -m "test(miniapp): 收口异常态性能安全与包体积"
```

---

### Task 12: 全量真实运行时与真机验收

**Files:**

- Create: `miniapp/tests/e2e/phase4-full.spec.ts`
- Modify: `docs/plans/miniapp-phase1-acceptance.md`
- Create: `E:/tmp/phase4-runtime-evidence.md`（仓库外）

**Interfaces:**

- Consumes: 本机已登录微信开发者工具 MCP、真实后端、真实 PostgreSQL、测试 AppID。
- Produces: 全量运行时 E2E 证据与真机人工验收记录。

- [ ] **Step 1: 写全量用例**

覆盖核心交易、消息通知、全部剩余域至少一条真实读链路、关键写链路、权限拒绝、异常态；禁止 mock 和 route 拦截。

- [ ] **Step 2: 本机 MCP 验收**

逐项核对 `loginExpired=false`、项目打开、currentPage/pageStack、WXML/截图、真实 `wx.login` code、真实后端回读；MCP 不可用时只记录待验收，不得宣称通过。

- [ ] **Step 3: 真机人工验收**

测试微信号手机号同意/拒绝、身份绑定与 ERP 用户数核对、TOTP 用户拒绝路径、正式 AppID 切换前置条件。

- [ ] **Step 4: 提交证据**

```bash
git add miniapp/tests/e2e/phase4-full.spec.ts docs/plans/miniapp-phase1-acceptance.md
git commit -m "test(miniapp): 补齐阶段4全量运行时与真机证据"
```

---

### Task 13: PR 必需检查、CI 回读与阶段末收口

**Files:**

- Modify: `.github/workflows/miniapp-checks.yml`
- Modify: `.github/workflows/miniapp-windows-build.yml`
- Modify: `docs/plans/miniapp-phase1-acceptance.md`
- Create: `docs/plans/miniapp-final-handover.md`

**Interfaces:**

- Consumes: 所有前述任务、PR head、CI run、验收记录。
- Produces: 必需检查配置、完整 CI 证据、阶段末交接文档。

- [ ] **Step 1: 配置必需检查**

由用户明确授权后，将 `miniapp-checks` 与 `miniapp-windows-build` 设为 PR 必需检查；未授权时只记录待配置。

- [ ] **Step 2: 回读 CI**

按完整 40 位 head SHA 查询全部 run，jobs 分页完整，skip 有解释；任何真红先根因修复。

- [ ] **Step 3: 阶段末交接**

`miniapp-final-handover.md` 记录已完成域、未完成项、风险接受、正式 AppID/灰度状态、回滚方案；明确不包含旧小程序下线。

- [ ] **Step 4: 提交**

```bash
git add .github/workflows docs/plans
git commit -m "docs(miniapp): 完成阶段末交接与必需检查记录"
```

---

### Task 14: 阶段末前置与产品裁定收口

**Files:**

- Modify: `docs/plans/miniapp-phase1-acceptance.md`
- Create: `docs/plans/miniapp-phase4-decisions.md`
- Modify: `miniapp/src/shared/config/runtime.ts`
- Modify: `backend/src/services/wechat_miniapp_service.rs`
- Modify: `backend/src/services/sales_return_service.rs`
- Modify: `backend/src/services/bi_analysis_service.rs`
- Modify: `docs/plans/miniapp-final-handover.md`

**Interfaces:**

- Consumes: Task 1–13 的所有证据、`.env`/Secrets schema、产品裁定记录。
- Produces: 正式 AppID/灰度、TOTP、access_token 多实例、销售退货累计与行追溯、BI 利润脱敏、真实支付回调、RLS provisioning、风险接受的明确状态与可执行收口。

- [ ] **Step 1: 建立裁定台账**

`miniapp-phase4-decisions.md` 每项记录 `decision | owner | evidence | status | blocker`。至少包含：

1. 正式新 AppID 与测试号隔离、切换时点、灰度范围。
2. TOTP 用户是否支持小程序二次验证；未裁定前保持拒绝，不绕过 2FA。
3. 微信 `access_token` 多实例部署是否改分布式缓存或统一取号实例。
4. 销售退货跨多单累计已发数量上限、原订单行/出库行引用与多行/多批次退货支持。
5. BI 利润字段脱敏口径与真实支付回调授权。
6. RLS fail-closed 迁移与非 superuser 运行角色 provisioning；ignored 真库用例必须实际执行。
7. npm/cargo 审计风险接受签署状态；未签署保持阻断。

- [ ] **Step 2: 写失败测试**

```ts
it('requires an explicit phase4 decision for every blocking item', () => {
  const ledger = readFileSync('docs/plans/miniapp-phase4-decisions.md', 'utf8')
  for (const item of [
    '正式新 AppID',
    'TOTP',
    'access_token',
    '销售退货累计',
    'BI 利润字段',
    '真实支付回调',
    'RLS provisioning',
    '风险接受',
  ]) {
    expect(ledger).toContain(item)
  }
})
```

- [ ] **Step 3: 实现或记录不可实现项**

可代码收口的项目补代码与测试；需产品/授权裁定的项目保持 `BLOCKED`，不得用默认口径推进。正式 AppID 与灰度配置不得写入仓库，只记录 Secret 名称与切换证据路径。

- [ ] **Step 4: 提交**

```bash
git add docs/plans miniapp/src/shared/config/runtime.ts backend/src/services
git commit -m "docs(miniapp): 收口阶段末前置与产品裁定台账"
```

---

## Execution Order and Acceptance Gate

1. Task 1 必须先完成，后续域共享组件与契约不能各写一套。
2. Task 2–9 按依赖顺序推进；遇产品口径未定时，只暂停该域，不阻塞其他域。
3. Task 10–14 只有在所有业务域真实接入且静态门通过后启动。
4. 阶段末完成定义：195 页逐页证据齐全、权限矩阵通过、异常态/包体积/性能/安全通过、全量运行时与真机验收通过、必需检查配置完成、阶段末前置与产品裁定收口、CI 全绿。
5. 旧 `miniprogram/` 下线不在本计划内；删除旧静态门/旧发布入口也不在本计划内。
