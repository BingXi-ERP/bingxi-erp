import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层补测扫尾（仅真实访问）——收拢原 50/51/52 sweep 中只做"访问 + 内容
 * 容器断言"的页签。本文件刻意不含表格行 / 弹窗 / 表单提交类选择器文本，
 * 门禁不会据此给页签记任何维度覆盖；这些页签在基线按判据边界 / 待补条件
 * 如实登记（交付测试方口径：仅真实访问记未覆盖）。
 *
 * 各页签的容器选择器取自页面真实根容器 class；无专属根容器的用默认容器。
 */
const DEFAULT_SEL = '.el-card, .el-form, .el-tabs, .el-empty';

const CASES: ReadonlyArray<{ name: string; path: string; sel?: string }> = [
  {
    name: '/production',
    path: '/production?workspace_tab=gantt',
  },
  {
    name: '/inventory',
    path: '/inventory?workspace_tab=five-dimension',
  },
  {
    name: '/logistics',
    path: '/logistics?workspace_tab=scanner',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=assist',
  },
  {
    name: '/omni-audit',
    path: '/omni-audit?workspace_tab=slow-query',
  },
  {
    name: '/print-templates',
    path: '/print-templates?workspace_tab=export-approvals',
  },
  {
    name: '/notification',
    path: '/notification?workspace_tab=notifications',
  },
  {
    name: '/notification',
    path: '/notification?workspace_tab=payment-channels',
  },
  {
    name: '/system-update',
    path: '/system-update?workspace_tab=failover',
  },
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
    name: '/system-update',
    path: '/system-update?workspace_tab=number-rules',
    sel: '.number-rules',
  },
  {
    name: '/customer',
    path: '/customer?workspace_tab=credit',
    sel: '.customer-credit',
  },
  {
    name: '/customer',
    path: '/customer?workspace_tab=assignment',
    sel: '.assignment-page',
  },
  {
    name: '/production',
    path: '/production?workspace_tab=capacity',
    sel: '.capacity-page',
  },
  {
    name: '/production',
    path: '/production?workspace_tab=shortage',
    sel: '.material-shortage-page',
  },
  {
    name: '/production',
    path: '/production?workspace_tab=scheduling',
    sel: '.scheduling-page',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=main',
    sel: '.page',
  },
  {
    name: '/inventory',
    path: '/inventory?workspace_tab=batches',
    sel: '.inventory-batch-page',
  },
  {
    name: '/warehouse',
    path: '/warehouse?workspace_tab=count',
    sel: '.count-page',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=periods',
    sel: '.accounting-period-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=budget',
    sel: '.budget-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=currency',
    sel: '.currency-page',
  },
];

test.describe('元素层补测扫尾：仅真实访问（不冒领维度覆盖）', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 页面内容渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
      // 整页可见定位：单 tab workspace 不渲染 aria-hidden=false 的面板结构，
      // 面板限定选择器会恒空（48 号同款教训）；visible 过滤排除隐藏面板。
      await expect(
        page
          .locator(c.sel ?? DEFAULT_SEL)
          .filter({ visible: true })
          .first(),
        `${c.path} 应渲染可见内容容器`
      ).toBeVisible({ timeout: 30_000 });
    });
  }
});
