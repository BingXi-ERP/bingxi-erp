/**
 * 页面加载冒烟（参数化合并，第 1/5 组）。
 * 原为逐字节同构的 smoke spec（只做 goto + 容器断言），合并为路由表 + 参数化用例。
 * 拆成 5 组是为了让 playwright --shard=N/5 能均衡分配到各片（单个大文件 hash 集中会空片）。
 * 登录态由全局 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

const ROUTES: Array<[string, string]> = [
  ['/403', '403'],
  ['/ai-extend/process-optimization', 'ai-extend-process-optimization'],
  ['/bpm', 'bpm'],
  ['/color-cards/detail/1', 'color-cards-detail-id'],
  ['/color-cards/list?workspace_tab=sales-price', 'sales-price'],
  ['/custom-orders/1/track', 'custom-orders-id-track'],
  ['/customer?workspace_tab=leads', 'crm-leads'],
  ['/dye-batch?workspace_tab=recipes', 'dye-recipe'],
  ['/fixed-assets', 'fixed-assets'],
  ['/inventory', 'inventory'],
  ['/notification', 'notification'],
  ['/omni-audit?workspace_tab=slow-query', 'system-slow-query'],
  ['/production', 'production'],
  ['/purchase', 'purchase'],
  ['/purchase?workspace_tab=returns', 'purchase-return'],
  ['/quotations/1/edit', 'quotations-id-edit'],
  ['/sales?workspace_tab=custom', 'custom-orders'],
  ['/system-update', 'system-update'],
  ['/voucher', 'voucher'],
  ['/warehouse?workspace_tab=adjustment', 'inventory-adjustment'],
];

test.describe('页面加载冒烟（参数化 1/5）', () => {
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
