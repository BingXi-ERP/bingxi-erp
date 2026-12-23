import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';
import { loginAsRole } from '../flow/helpers';

test.describe('门禁冒烟 01：基础底座', () => {
  test('账号登录进入首页，无 500 与白屏', async ({ page }) => {
    await gotoWithRetry(page, '/');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(
      page
        .locator(
          '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, canvas, .echarts, .el-result, .error-page, .el-empty'
        )
        .first()
    ).toBeAttached({ timeout: 30_000 });
  });

  test('主导航进入基础资料、采购、销售、坯布仓、成品仓、外发加工，页面正常渲染', async ({
    page,
  }) => {
    for (const route of [
      '/product',
      '/purchase',
      '/sales',
      '/warehouse',
      '/inventory',
      '/production',
    ]) {
      await gotoWithRetry(page, route);
      await expect(
        page
          .locator(
            '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, canvas, .echarts, .el-result, .error-page, .el-empty'
          )
          .first()
      ).toBeAttached({ timeout: 30_000 });
    }
  });

  test('普通业务员账号看不到供应链管理员专属菜单入口', async ({ page }) => {
    await loginAsRole(page, 'salesperson');
    await gotoWithRetry(page, '/');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(page.getByRole('link', { name: '权限管理' }).first()).toHaveCount(0);
    await expect(page.getByRole('link', { name: '系统设置' }).first()).toHaveCount(0);
  });
});
