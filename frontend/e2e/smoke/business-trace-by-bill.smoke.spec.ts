import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

/**
 * 业务追溯·单据号五选一追溯（by-bill）真链路冒烟。
 *
 * 覆盖新增端点 GET /business-trace/by-bill：进页面 → 切「单据号追溯」tab →
 * 选单据类型 → 填单号 → 点查询，断言该端点真实被前端调用并返回（真后端）。
 * 单号用不会命中的占位值：端点应 404（未找到追溯链），断言请求到达且状态码在
 * {200,404} 内即证明「按单据号检索」链路通——不伪造业务数据。
 */
test.describe('business-trace 单据号追溯冒烟测试', () => {
  test('by-bill 端点经真实 UI 触发', async ({ page }) => {
    await gotoWithRetry(page, '/business-trace');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

    // 切到「单据号追溯」tab
    await page.getByRole('tab', { name: '单据号追溯' }).click();

    // 激活面板内定位（避免命中其它 tab 的「追溯」按钮）
    const pane = page.locator('.el-tab-pane:visible').first();
    await expect(pane).toBeVisible({ timeout: 30_000 });

    // 单据类型下拉已默认「出货单号」，填一个不会命中的占位单号
    const noInput = pane
      .locator('.el-form-item')
      .filter({ hasText: '单据号' })
      .locator('input')
      .first();
    await noInput.fill('E2E-NO-SUCH-DELIVERY-000');

    // 点击查询并拦截 by-bill 响应：断言端点真实被调用、返回 200/404
    const respPromise = page.waitForResponse(r => r.url().includes('/business-trace/by-bill'), {
      timeout: 30_000,
    });
    await pane.getByRole('button', { name: '追溯' }).first().click();
    const resp = await respPromise;
    expect([200, 404]).toContain(resp.status());
  });
});
