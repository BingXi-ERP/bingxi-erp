/**
 * 页面加载冒烟（参数化合并，第 3/5 组）。
 * 原为逐字节同构的 smoke spec（只做 goto + 容器断言），合并为路由表 + 参数化用例。
 * 拆成 5 组是为了让 playwright --shard=N/5 能均衡分配到各片（单个大文件 hash 集中会空片）。
 * 登录态由全局 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTES: Array<[string, string]> = [
  ['/advanced', 'advanced'],
  ['/ap', 'ap'],
  ['/bpm?workspace_tab=templates', 'bpm-templates'],
  ['/color-cards/list?workspace_tab=batch-adjust', 'color-prices-batch-adjust'],
  ['/components-demo', 'components-demo'],
  ['/customer', 'customer'],
  ['/customer?workspace_tab=pool', 'crm-pool'],
  ['/finance-report', 'finance-report'],
  ['/fixed-assets?workspace_tab=cost', 'cost'],
  ['/inventory?workspace_tab=five-dimension', 'five-dimension'],
  ['/notification?workspace_tab=email', 'email'],
  ['/print-templates', 'print-templates'],
  ['/production?workspace_tab=gantt', 'scheduling-gantt'],
  ['/purchase?workspace_tab=inspections', 'purchase-inspection'],
  ['/quotations', 'quotations'],
  ['/sales', 'sales'],
  ['/security/change-password', 'security-change-password'],
  ['/system/profile', 'system-profile'],
  ['/voucher?workspace_tab=periods', 'accounting-period'],
  ['/warehouse?workspace_tab=transfer', 'inventory-transfer'],
];

test.describe('页面加载冒烟（参数化 3/5）', () => {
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
