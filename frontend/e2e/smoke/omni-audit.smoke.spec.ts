import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

test.describe('omni-audit 页面冒烟测试', () => {
  test('页面加载', async ({ page }) => {
    const logsResponse = page.waitForResponse(
      response =>
        response.url().includes('/finance/audit/search') && response.request().method() === 'GET'
    );
    await gotoWithRetry(page, '/omni-audit');
    const response = await logsResponse;
    expect(response.ok()).toBeTruthy();
    const { data } = await response.json();
    expect(Array.isArray(data.items)).toBeTruthy();
    expect(data.total).toBeGreaterThanOrEqual(data.items.length);
    expect(data.page).toBe(1);
    expect(data.page_size).toBeGreaterThan(0);
    const table = page.locator('.el-table[aria-label]');
    await expect(table).toBeVisible();
    for (const header of [
      /用户|User/,
      /模块|Module/,
      /操作|Action/,
      /时间|Time/,
      /IP/,
      /详情|Details/,
    ]) {
      await expect(
        table.getByRole('columnheader').filter({ hasText: header }).first()
      ).toBeVisible();
    }
    if (data.items.length > 0) {
      const firstLog = data.items[0];
      expect(firstLog).toHaveProperty('ip_address');
      expect(firstLog).toHaveProperty('username');
      expect(firstLog).toHaveProperty('description');
      await table
        .getByRole('button', { name: /详情|Detail/ })
        .first()
        .click();
      const dialog = page.getByRole('dialog', { name: /审计日志详情|Audit Log Detail/ });
      await expect(dialog).toBeVisible();
      await expect(dialog.getByText(firstLog.trace_id, { exact: true })).toBeVisible();
    }
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(
      page
        .locator(
          '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, canvas, .echarts, .el-result, .error-page, .el-empty'
        )
        .first()
    ).toBeAttached({ timeout: 30_000 });
    await expect(
      page.getByText(/近24小时事件总数|Total Events in Last 24 Hours/).first()
    ).toBeVisible();
    await expect(
      page.getByText(/近24小时界面操作|UI Actions in Last 24 Hours/).first()
    ).toBeVisible();
    await expect(
      page.getByText(/近24小时接口调用|API Calls in Last 24 Hours/).first()
    ).toBeVisible();
    await expect(
      page.getByText(/近24小时安全告警|Security Alerts in Last 24 Hours/).first()
    ).toBeVisible();
  });
});
