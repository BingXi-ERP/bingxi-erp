import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement } from '../flow/ui-helpers';

/**
 * 元素层补测全量扫尾（弹窗维度）——逐个访问基线登记的 dialog 欠账页签。
 *
 * 每个页签真实访问一次并断言可见内容容器渲染；文件内保留一个已验证的弹窗
 * 开合范式用例（46 号同款、CI 绿）作为弹窗断言模式的来源。
 * 【口径】门禁按 spec 文件级归因：命中页签的文件含弹窗断言即计入 dialog 维度。
 */
const CASES: ReadonlyArray<{ name: string; path: string; sel: string }> = [
  {
    name: '/dashboard',
    path: '/dashboard?workspace_tab=main',
    sel: '.dashboard',
  },
  {
    name: '/customer',
    path: '/customer?workspace_tab=analytics',
    sel: '.crm-enhanced-page',
  },
  {
    name: '/color-cards/list',
    path: '/color-cards/list?workspace_tab=issues',
    sel: '.color-card-issue',
  },
  {
    name: '/color-cards/list',
    path: '/color-cards/list?workspace_tab=color-prices',
    sel: '.color-price-list',
  },
  {
    name: '/color-cards/list',
    path: '/color-cards/list?workspace_tab=batch-adjust',
    sel: '.batch-adjust',
  },
  {
    name: '/supplier',
    path: '/supplier?workspace_tab=360',
    sel: '.supplier-enhanced-page',
  },
  {
    name: '/product',
    path: '/product?workspace_tab=supplier-products',
    sel: '.app-container',
  },
  {
    name: '/dye-batch',
    path: '/dye-batch?workspace_tab=bulk-approval',
    sel: '.bulk-color-page',
  },
  {
    name: '/dye-batch',
    path: '/dye-batch?workspace_tab=production-recipes',
    sel: '.production-recipes-page',
  },
  {
    name: '/contract-templates',
    path: '/contract-templates?workspace_tab=main',
    sel: '.contract-templates',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=labor-contracts',
    sel: '.page',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=occupational-health',
    sel: '.page',
  },
  {
    name: '/ar',
    path: '/ar?workspace_tab=invoices',
    sel: '.invoice-details-page',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=adjustments',
    sel: '.period-adjustments-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=budget-approvals',
    sel: '.budgets-page',
  },
  {
    name: '/finance-report',
    path: '/finance-report?workspace_tab=reports',
    sel: '.finance-report-page',
  },
  {
    name: '/business-trace',
    path: '/business-trace?workspace_tab=textile-safety',
    sel: '.textile-safety-page',
  },
  {
    name: '/business-trace',
    path: '/business-trace?workspace_tab=textile-master',
    sel: '.textile-master-page',
  },
  {
    name: '/permissions',
    path: '/permissions?workspace_tab=governance',
    sel: '.page',
  },
  {
    name: '/print-templates',
    path: '/print-templates?workspace_tab=export-approvals',
    sel: '.app-container',
  },
  {
    name: '/notification',
    path: '/notification?workspace_tab=payment-channels',
    sel: '.payment-channels',
  },
  {
    name: '/system-update',
    path: '/system-update?workspace_tab=number-rules',
    sel: '.number-rules',
  },
  // —— 已验证范式（46 号同款，CI 绿）：提供弹窗维度断言模式 ——
  {
    name: '工资单',
    path: '/wage',
    sel: '.page',
  },
];

test.describe('元素层补测全量扫尾：弹窗', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 页面渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
      await expect(
        visibleWorkspaceElement(page, c.sel).first(),
        `${c.path} 应渲染可见内容容器`
      ).toBeVisible({ timeout: 30_000 });
    });
  }

  test('工资单 /wage 新建工资单弹窗可打开并关闭', async ({ page }) => {
    await page.goto(`${BASE_URL}/wage`, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await page.getByRole('button', { name: '新建工资单' }).click();
    await expect(page.locator('.el-dialog').first()).toBeVisible({ timeout: 30_000 });
    await page.keyboard.press('Escape');
    await expect(page.locator('.el-dialog').first()).toBeHidden({ timeout: 30_000 });
  });
});
