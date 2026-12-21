/**
 * 页面加载冒烟（参数化合并，第 2/5 组）。
 * 原为逐字节同构的 smoke spec（只做 goto + 容器断言），合并为路由表 + 参数化用例。
 * 拆成 5 组是为了让 playwright --shard=N/5 能均衡分配到各片（单个大文件 hash 集中会空片）。
 * 登录态由全局 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTES: Array<[string, string]> = [
  ['/404', '404'],
  ['/ai-extend?workspace_tab=quality-prediction', 'ai-extend-quality-prediction'],
  ['/bpm?workspace_tab=definitions', 'bpm-definitions'],
  ['/color-cards/list', 'color-cards-list'],
  ['/color-prices/detail/1', 'color-prices-detail-id'],
  ['/custom-orders/new', 'custom-orders-new'],
  ['/customer?workspace_tab=opportunities', 'crm-opportunities'],
  ['/finance', 'finance'],
  ['/fixed-assets?workspace_tab=budget', 'budget'],
  ['/inventory?workspace_tab=batches', 'inventory-batch'],
  ['/notification?workspace_tab=api-gateway', 'api-gateway'],
  ['/permissions?workspace_tab=data', 'data-permission'],
  ['/production?workspace_tab=capacity', 'capacity'],
  ['/purchase?workspace_tab=contracts', 'purchase-contract'],
  ['/quality', 'quality-standards'],
  ['/quotations/new', 'quotations-new'],
  ['/sales?workspace_tab=returns', 'sales-returns'],
  ['/system-update?workspace_tab=failover', 'admin-failover'],
  ['/voucher?workspace_tab=assist', 'assist-accounting'],
  ['/warehouse?workspace_tab=count', 'inventory-count'],
];

test.describe('页面加载冒烟（参数化 2/5）', () => {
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
