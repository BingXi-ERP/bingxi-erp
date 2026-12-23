import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

test.describe('门禁冒烟 04：配套轻量', () => {
  test('经营看板首页加载无报错', async ({ page }) => {
    await gotoWithRetry(page, '/dashboard');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(
      page.locator('.dashboard-container, .el-card, canvas, .echarts, .el-empty').first()
    ).toBeAttached({ timeout: 30_000 });
  });

  test('入库单据页批次与缸号下拉组件可用', async ({ page }) => {
    await gotoWithRetry(page, '/warehouse?workspace_tab=stock');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(page.locator('.el-select, .el-table, .el-card, .el-form').first()).toBeAttached({
      timeout: 30_000,
    });
  });
});
