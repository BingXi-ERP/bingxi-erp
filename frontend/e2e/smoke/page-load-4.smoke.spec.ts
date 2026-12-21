/**
 * 页面加载冒烟（参数化合并，第 4/5 组）。
 * 原为逐字节同构的 smoke spec（只做 goto + 容器断言），合并为路由表 + 参数化用例。
 * 拆成 5 组是为了让 playwright --shard=N/5 能均衡分配到各片（单个大文件 hash 集中会空片）。
 * 登录态由全局 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTES: Array<[string, string]> = [
  ['/ai-extend', 'ai-extend'],
  ['/ar', 'ar'],
  ['/business-trace', 'business-trace'],
  ['/color-cards/list?workspace_tab=color-prices', 'color-prices-list'],
  ['/crm/detail/1', 'crm-detail-id'],
  ['/customer?workspace_tab=assignment', 'crm-assignment'],
  ['/dashboard', 'dashboard'],
  ['/finance-report?workspace_tab=analysis', 'financial-analysis'],
  ['/fixed-assets?workspace_tab=currency', 'currency'],
  ['/logistics', 'logistics'],
  ['/notification?workspace_tab=import', 'data-import'],
  ['/product', 'product'],
  ['/production?workspace_tab=scheduling', 'scheduling'],
  ['/purchase?workspace_tab=prices', 'purchase-price'],
  ['/quotations/1', 'quotations-id'],
  ['/sales-analysis', 'sales-analysis'],
  ['/security/two-factor-setup', 'security-two-factor-setup'],
  ['/users?workspace_tab=departments', 'departments'],
  ['/voucher?workspace_tab=subjects', 'account-subject'],
];

test.describe('页面加载冒烟（参数化 4/5）', () => {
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
