/**
 * 页面加载冒烟（参数化合并，第 5/5 组）。
 * 原为逐字节同构的 smoke spec（只做 goto + 容器断言），合并为路由表 + 参数化用例。
 * 拆成 5 组是为了让 playwright --shard=N/5 能均衡分配到各片（单个大文件 hash 集中会空片）。
 * 登录态由全局 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTES: Array<[string, string]> = [
  ['/ai-extend/process-detail/1', 'ai-extend-process-detail-id'],
  ['/ar?workspace_tab=reconciliation', 'ar-reconciliation'],
  ['/color-cards/create', 'color-cards-create'],
  ['/color-cards/list?workspace_tab=issues', 'color-cards-issues'],
  ['/custom-orders/1', 'custom-orders-id'],
  ['/customer?workspace_tab=credit', 'customer-credit'],
  ['/dye-batch', 'dye-batch'],
  ['/finance-report?workspace_tab=templates', 'report-templates'],
  ['/fixed-assets?workspace_tab=fund', 'fund'],
  ['/logistics?workspace_tab=scanner', 'barcode-scanner'],
  ['/omni-audit?workspace_tab=logs', 'system-audit-log'],
  ['/product?workspace_tab=greige', 'greige-fabrics'],
  ['/production?workspace_tab=shortage', 'material-shortage'],
  ['/purchase?workspace_tab=receipts', 'purchase-receipt'],
  ['/quotations/1/approval', 'quotations-id-approval'],
  ['/sales?workspace_tab=contracts', 'sales-contract'],
  ['/supplier?workspace_tab=evaluation', 'supplier-evaluation'],
  ['/users?workspace_tab=security', 'security'],
  ['/warehouse', 'warehouse'],
];

test.describe('页面加载冒烟（参数化 5/5）', () => {
  for (const [route, name] of ROUTES) {
    test(`${name}：页面加载`, async ({ page }) => {
      await gotoWithRetry(page, route);
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
      await expect(
        page
          .locator(
            '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, canvas, .echarts, .el-result, .error-page, .el-empty'
          )
          .first()
      ).toBeAttached({ timeout: 30_000 });
    });
  }
});
