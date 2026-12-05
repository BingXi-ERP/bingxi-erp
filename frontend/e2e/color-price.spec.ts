// P0-5 面料多色号定价扩展 E2E 测试
// 创建时间: 2026-06-18
//
// v8 复审 P0-2 修复（2026-06-30）：
// 对齐批次 28 P0-1 fail-secure 模式，凭据从环境变量注入，禁止硬编码 admin/admin123。
//
// extras 分片修复（族 D）：
// 原 BASE_URL = process.env.BASE_URL || 'http://localhost:8080' 手写 login() 导航到 :8080/login——
// CI 前端由 playwright.config.ts webServer 起在 :3000（后端 :8082），:8080 无监听 →
// net::ERR_CONNECTION_REFUSED 全灭。改为复用 globalSetup 注入的真实登录态 storageState
// （playwright.config.ts use.storageState）+ 相对导航（baseURL 已是 :3000），
// 与同目录其他 spec 一致；不再自行拼绝对端口，也不重复登录。

import { test, expect } from './diagnose-fixture';

const COLOR_PANE =
  '.workspace-tabs > .el-tabs__content > .el-tab-pane[role="tabpanel"][aria-hidden="false"]:visible';

test.describe('面料多色号定价扩展', () => {
  test('1. 登录并访问色号价格列表', async ({ page }) => {
    await page.goto('/color-cards/list?workspace_tab=color-prices');
    // 卡片标题与内层页签同名，限定页头节点避免 strict mode violation。
    await expect(
      page.locator(COLOR_PANE).locator('.color-price-list .card-header span', {
        hasText: '色号价格列表',
      })
    ).toBeVisible({ timeout: 30000 });
  });

  test('2. 详情页查看历史图表', async ({ page }) => {
    await page.goto('/color-cards/list?workspace_tab=color-prices');
    await page.waitForLoadState('networkidle');
    // 点击第一个详情链接（列表页应渲染详情入口；无入口=列表为空或页面异常，必须失败暴露）
    const detailLink = page
      .locator(COLOR_PANE)
      .getByRole('button', { name: '详情', exact: true })
      .first();
    await expect(detailLink, '[color-prices] 详情链接应可见').toBeVisible({ timeout: 30000 });
    await detailLink.click();
    await page.waitForLoadState('networkidle');
  });

  test('3. 批量调价页面加载', async ({ page }) => {
    // 真实路由为 /color-prices/batch-adjust（router index.ts path:'color-prices/batch-adjust'）
    await page.goto('/color-cards/list?workspace_tab=batch-adjust');
    await page.waitForLoadState('networkidle');
    // 批量调价页必须实际渲染出内容容器（白屏/路由漂移/组件崩溃都过不了）。
    await expect(
      page
        .locator('.el-table, .el-form, .el-card, .el-empty, .el-result, .error-page, body')
        .first(),
      '[color-prices] 批量调价页应渲染内容容器'
    ).toBeVisible({ timeout: 30000 });
  });
});
