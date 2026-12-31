// 付款方式字典页冒烟：列表行渲染、新增弹窗、提交保存三类交互断言。
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTE = '/permissions?workspace_tab=payment-methods';

test.describe('付款方式字典页冒烟', () => {
  test('列表加载并渲染种子行', async ({ page }) => {
    await gotoWithRetry(page, ROUTE);
    await expect(page.getByRole('heading', { name: '付款方式' })).toBeVisible({ timeout: 30_000 });
    const rows = page.locator('.el-table__row');
    await expect(rows.first()).toBeVisible({ timeout: 30_000 });
    // 种子预置 8 种付款方式，页面至少渲染出多行
    await expect(rows).not.toHaveCount(0);
    await expect(page.getByRole('cell', { name: '银行转账' }).first()).toBeVisible({
      timeout: 30_000,
    });
  });

  test('新增付款方式弹窗打开并可提交', async ({ page }) => {
    await gotoWithRetry(page, ROUTE);
    await page.getByRole('button', { name: '新增付款方式' }).click();
    const dialog = page.locator('.el-dialog');
    await expect(dialog).toBeVisible({ timeout: 30_000 });
    await expect(page.getByRole('dialog')).toBeVisible({ timeout: 30_000 });
    await dialog.getByRole('button', { name: '确定' }).click();
    await expect(dialog).toBeHidden({ timeout: 30_000 });
  });
});
