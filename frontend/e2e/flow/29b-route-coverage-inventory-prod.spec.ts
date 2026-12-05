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

  // ===== 库存域剩余路由 =====
  test('库存管理总页 /inventory', async ({ page }) => {
    await visitPage(page, '/inventory');
    await verifyTable(page);
  });
  test('库存调整(旧路径) /warehouse?workspace_tab=adjustment', async ({ page }) => {
    await visitPage(page, '/warehouse?workspace_tab=adjustment');
    await verifyTable(page);
  });
  test('库存批次 /inventory?workspace_tab=batches', async ({ page }) => {
    await visitPage(page, '/inventory?workspace_tab=batches');
    await verifyTable(page);
  });
  test('库存盘点(旧路径) /warehouse?workspace_tab=count', async ({ page }) => {
    await visitPage(page, '/warehouse?workspace_tab=count');
    await verifyTable(page);
  });
  test('库存调拨(旧路径) /warehouse?workspace_tab=transfer', async ({ page }) => {
    await visitPage(page, '/warehouse?workspace_tab=transfer');
    await verifyTable(page);
  });
  test('物流 /logistics', async ({ page }) => {
    await visitPage(page, '/logistics');
    await verifyTable(page);
  });

  // ===== 生产域剩余路由 =====
  test('生产管理总页 /production', async ({ page }) => {
    await visitPage(page, '/production');
    await verifyTable(page);
  });
  test('质量标准 /quality', async ({ page }) => {
    await visitPage(page, '/quality');
    await verifyTable(page);
  });
  // 面料域由 /fabric 单页拆为三个独立页，原三个页签各自成为唯一入口
  test('坯布管理 /product?workspace_tab=greige', async ({ page }) => {
    await visitPage(page, '/product?workspace_tab=greige');
    await verifyTable(page);
  });
  test('染色配方 /dye-batch?workspace_tab=recipes', async ({ page }) => {
    await visitPage(page, '/dye-batch?workspace_tab=recipes');
    await verifyTable(page);
  });
  test('染色批次 /dye-batch', async ({ page }) => {
    await visitPage(page, '/dye-batch');
    await verifyTable(page);
  });
});
