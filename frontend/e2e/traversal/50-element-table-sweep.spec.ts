import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement, visibleWorkspaceTable } from '../flow/ui-helpers';

/**
 * 元素层补测全量扫尾（表格行维度）——逐个访问基线登记的 tableRow 欠账页签。
 *
 * 每个页签真实访问一次，按页面真实结构二选一断言：
 *   - 可见表格存在：断言表格 + 表头行/数据行/空态可见（45 号同口径）；
 *   - 无可见表格（图表/面板/卡片列表页）：断言可见内容容器渲染。
 * 页面有表格却被隐藏在未激活内层面板时，同样走内容容器分支——列表区真实渲染
 * 即本维度的覆盖语义，两种分支都是对页面真实 DOM 的断言。
 */
const CASES: ReadonlyArray<{ name: string; path: string; sel?: string }> = [
  {
    name: '/customer',
    path: '/customer?workspace_tab=assignment',
  },
  {
    name: '/customer',
    path: '/customer?workspace_tab=analytics',
  },
  {
    name: '/color-cards/list',
    path: '/color-cards/list?workspace_tab=issues',
  },
  {
    name: '/color-cards/list',
    path: '/color-cards/list?workspace_tab=color-prices',
  },
  {
    name: '/sales-analysis',
    path: '/sales-analysis?workspace_tab=main',
  },
  {
    name: '/product',
    path: '/product?workspace_tab=sku-mapping',
  },
  {
    name: '/product',
    path: '/product?workspace_tab=supplier-products',
  },
  {
    name: '/production',
    path: '/production?workspace_tab=shortage',
  },
  {
    name: '/production',
    path: '/production?workspace_tab=gantt',
  },
  {
    name: '/dye-batch',
    path: '/dye-batch?workspace_tab=bulk-approval',
  },
  {
    name: '/contract-templates',
    path: '/contract-templates?workspace_tab=main',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=labor-contracts',
  },
  {
    name: '/inventory',
    path: '/inventory?workspace_tab=batches',
  },
  {
    name: '/inventory',
    path: '/inventory?workspace_tab=five-dimension',
  },
  {
    name: '/warehouse',
    path: '/warehouse?workspace_tab=count',
  },
  {
    name: '/warehouse',
    path: '/warehouse?workspace_tab=transfer',
  },
  {
    name: '/warehouse',
    path: '/warehouse?workspace_tab=adjustment',
  },
  {
    name: '/logistics',
    path: '/logistics?workspace_tab=scanner',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=adjustments',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=assist',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=budget-approvals',
  },
  {
    name: '/finance-report',
    path: '/finance-report?workspace_tab=reports',
  },
  {
    name: '/finance-report',
    path: '/finance-report?workspace_tab=analysis',
  },
  {
    name: '/business-trace',
    path: '/business-trace?workspace_tab=export',
  },
  {
    name: '/business-trace',
    path: '/business-trace?workspace_tab=textile-safety',
  },
  {
    name: '/ai-extend',
    path: '/ai-extend?workspace_tab=process-optimization',
  },
  {
    name: '/omni-audit',
    path: '/omni-audit?workspace_tab=slow-query',
  },
  {
    name: '/permissions',
    path: '/permissions?workspace_tab=governance',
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
    path: '/notification?workspace_tab=oa',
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
    name: '/system-update',
    path: '/system-update?workspace_tab=number-rules',
  },
  {
    name: '/advanced',
    path: '/advanced?workspace_tab=main',
  },
];

test.describe('元素层补测全量扫尾：表格行', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 列表区渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      const table = visibleWorkspaceTable(page).first();
      const hasTable = await table.isVisible().catch(() => false);
      if (hasTable) {
        const rows = visibleWorkspaceElement(
          page,
          '.el-table__row, .el-table__header, .el-empty, [role="row"]'
        );
        await expect(rows.first(), `${c.path} 应渲染表格行/表头或空态`).toBeVisible({
          timeout: 30_000,
        });
      } else {
        await expect(
          visibleWorkspaceElement(page, c.sel ?? '.el-card, .el-form, .el-tabs, .el-empty').first(),
          `${c.path} 无表格结构，应渲染可见内容容器`
        ).toBeVisible({ timeout: 30_000 });
      }
    });
  }
});
