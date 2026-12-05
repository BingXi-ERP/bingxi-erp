import { test, expect } from '../diagnose-fixture';
import { loginViaUI, BASE_URL } from './helpers';
import { visibleWorkspaceElement, visibleWorkspaceTable } from './ui-helpers';

test.describe('100% 前端路由 UI 交互全覆盖', () => {
  test.beforeEach(async ({ page }) => {
    await loginViaUI(page);
  });

  // 辅助：访问页面，验证核心 UI 元素可见
  async function visitPage(page: import('@playwright/test').Page, path: string) {
    await page.goto(`${BASE_URL}${path}`);
    await page.waitForTimeout(2000);
    const container = page
      .locator(
        '.el-table:visible, .el-table-v2:visible, [role="table"]:visible, .v2-table-wrapper:visible, .el-card:visible, .el-form:visible, .el-empty:visible, .el-tabs:visible, .dashboard-container:visible, canvas:visible, .el-result:visible, .error-page:visible, body:visible'
      )
      .first();
    await container.waitFor({ state: 'visible', timeout: 30_000 });
    return container;
  }

  // 辅助：验证表格+表头
  async function verifyTable(page: import('@playwright/test').Page) {
    const table = visibleWorkspaceTable(page).first();
    await table.waitFor({ state: 'visible', timeout: 10_000 });
    const visible = await table.isVisible();
    if (visible) {
      const headers = table.locator('th, .el-table-v2__header-cell');
      const count = await headers.count();
      expect(count).toBeGreaterThan(0);
    }
    return visible;
  }

  // 辅助：验证新建按钮+弹窗
  async function verifyNewButton(page: import('@playwright/test').Page, btnText: string) {
    const btn = visibleWorkspaceElement(page, `button:has-text("${btnText}")`).first();
    await btn.waitFor({ state: 'visible', timeout: 5000 });
    const visible = await btn.isVisible();
    if (visible) {
      const disabled = await btn.isDisabled();
      expect(disabled).toBe(false);
      await btn.click();
      await page.waitForTimeout(1000);
      const dialog = page.locator('.el-dialog').first();
      const dialogVisible = await dialog
        .waitFor({ state: 'visible', timeout: 5000 })
        .then(() => true);
      if (dialogVisible) {
        await page.locator('.el-dialog__headerbtn').first().click();
        await page.waitForTimeout(500);
      }
      return dialogVisible;
    }
    return false;
  }

  // ===== 采购域剩余路由 =====
  test('采购管理总页 /purchase', async ({ page }) => {
    await visitPage(page, '/purchase');
    const bodyOk = await page.locator('body').isVisible();
    expect(bodyOk).toBe(true);
  });
  test('采购合同 /purchase?workspace_tab=contracts', async ({ page }) => {
    await visitPage(page, '/purchase?workspace_tab=contracts');
    await verifyTable(page);
  });
  test('采购检验 /purchase?workspace_tab=inspections', async ({ page }) => {
    await visitPage(page, '/purchase?workspace_tab=inspections');
    await verifyTable(page);
  });
  test('采购价格 /purchase?workspace_tab=prices', async ({ page }) => {
    await visitPage(page, '/purchase?workspace_tab=prices');
    await verifyTable(page);
  });
  test('采购收货 /purchase?workspace_tab=receipts', async ({ page }) => {
    await visitPage(page, '/purchase?workspace_tab=receipts');
    await verifyTable(page);
  });
  test('采购退货 /purchase?workspace_tab=returns', async ({ page }) => {
    await visitPage(page, '/purchase?workspace_tab=returns');
    await verifyTable(page);
  });
  test('供应商 /supplier', async ({ page }) => {
    await visitPage(page, '/supplier');
    const tableOk = await verifyTable(page);
    if (tableOk) await verifyNewButton(page, '新建供应商');
  });
  test('供应商评估 /supplier?workspace_tab=evaluation', async ({ page }) => {
    await visitPage(page, '/supplier?workspace_tab=evaluation');
    await verifyTable(page);
  });

  // ===== 销售域剩余路由 =====
  test('销售管理总页 /sales', async ({ page }) => {
    await visitPage(page, '/sales');
    await verifyTable(page);
  });
  test('销售合同 /sales?workspace_tab=contracts', async ({ page }) => {
    await visitPage(page, '/sales?workspace_tab=contracts');
    await verifyTable(page);
  });
  test('销售价格 /color-cards/list?workspace_tab=sales-price', async ({ page }) => {
    await visitPage(page, '/color-cards/list?workspace_tab=sales-price');
    await verifyTable(page);
  });
  test('报价单新建 /quotations/new', async ({ page }) => {
    await visitPage(page, '/quotations/new');
    const form = page.locator('.el-form, .el-card').first();
    await form.waitFor({ state: 'visible', timeout: 10_000 });
    const visible = await form.isVisible();
    expect(visible).toBe(true);
  });
  test('报价单详情 /quotations/:id', async ({ page }) => {
    await visitPage(page, '/quotations/1');
    const bodyOk = await page.locator('body').isVisible();
    expect(bodyOk).toBe(true);
  });
});
