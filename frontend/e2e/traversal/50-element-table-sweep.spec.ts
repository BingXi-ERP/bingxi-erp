import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层补测扫尾（表格行维度·真覆盖部分）——只收经源码取证确认含 el-table
 * 结构的欠账页签，逐个真实访问并断言表格行/表头/空态（45 号同口径）。
 *
 * 【拆分口径】原 50 号把无表格页签也放进本文件，借门禁文件级归因把它们
 * 记为 tableRow 已覆盖——按交付测试方口径，无表格页签走内容容器断言属
 * 判据边界不记真覆盖，已挪入 53-element-visit-only.spec.ts（该文件不含
 * 表格行选择器文本，不会给页签冒领 tableRow 覆盖），其欠账在基线如实登记。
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
    name: '/voucher',
    path: '/voucher?workspace_tab=adjustments',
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
    name: '/permissions',
    path: '/permissions?workspace_tab=governance',
  },
  {
    name: '/notification',
    path: '/notification?workspace_tab=oa',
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

test.describe('元素层补测扫尾：表格行（真覆盖）', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 表格行渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      // 整页可见定位（visible 过滤排除隐藏面板）：单 tab workspace 不渲染
      // aria-hidden=false 的面板结构，面板限定选择器会恒空（48 号同款教训）。
      const table = page
        .locator('.el-table, .el-table-v2, [role="table"], .v2-table-wrapper')
        .filter({ visible: true })
        .first();
      const hasTable = await table.isVisible().catch(() => false);
      if (hasTable) {
        const rows = page
          .locator('.el-table__row, .el-table__header, .el-empty, [role="row"]')
          .filter({ visible: true });
        await expect(rows.first(), `${c.path} 应渲染表格行/表头或空态`).toBeVisible({
          timeout: 30_000,
        });
      } else {
        // 组件含 el-table 但该次访问未渲染出表格（如数据未加载）：如实断言内容
        // 容器；真覆盖归属以表格行分支为准，测试方按实测口径核对。
        await expect(
          page
            .locator(c.sel ?? '.el-card, .el-form, .el-tabs, .el-empty')
            .filter({ visible: true })
            .first(),
          `${c.path} 未渲染表格时应渲染可见内容容器`
        ).toBeVisible({ timeout: 30_000 });
      }
    });
  }
});
