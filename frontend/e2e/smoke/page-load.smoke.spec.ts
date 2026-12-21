/**
 * 页面加载冒烟（参数化合并）。
 *
 * 原为 99 个逐字节同构的 smoke spec（每个只做 goto + 容器断言，无交互），
 * 现合并为一张路由表 + 一个参数化用例：用例数不变（每路由 1 条）、覆盖不变，
 * 消除 99 份重复样板。登录态由全局 setup 的 storageState 复用，本文件不重复登录。
 */
import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

/** 路由 → 冒烟文件基名（保留原文件名便于追溯，quality-standards 与 quality 原都测 /quality，去重） */
const ROUTES: Array<[string, string]> = [
  ['/403', '403'],
  ['/404', '404'],
  ['/advanced', 'advanced'],
  ['/ai-extend', 'ai-extend'],
  ['/ai-extend/process-detail/1', 'ai-extend-process-detail-id'],
  ['/ai-extend/process-optimization', 'ai-extend-process-optimization'],
  ['/ai-extend?workspace_tab=quality-prediction', 'ai-extend-quality-prediction'],
  ['/ap', 'ap'],
  ['/ar', 'ar'],
  ['/ar?workspace_tab=reconciliation', 'ar-reconciliation'],
  ['/bpm', 'bpm'],
  ['/bpm?workspace_tab=definitions', 'bpm-definitions'],
  ['/bpm?workspace_tab=templates', 'bpm-templates'],
  ['/business-trace', 'business-trace'],
  ['/color-cards/create', 'color-cards-create'],
  ['/color-cards/detail/1', 'color-cards-detail-id'],
  ['/color-cards/list', 'color-cards-list'],
  ['/color-cards/list?workspace_tab=batch-adjust', 'color-prices-batch-adjust'],
  ['/color-cards/list?workspace_tab=color-prices', 'color-prices-list'],
  ['/color-cards/list?workspace_tab=issues', 'color-cards-issues'],
  ['/color-cards/list?workspace_tab=sales-price', 'sales-price'],
  ['/color-prices/detail/1', 'color-prices-detail-id'],
  ['/components-demo', 'components-demo'],
  ['/crm/detail/1', 'crm-detail-id'],
  ['/custom-orders/1', 'custom-orders-id'],
  ['/custom-orders/1/track', 'custom-orders-id-track'],
  ['/custom-orders/new', 'custom-orders-new'],
  ['/customer', 'customer'],
  ['/customer?workspace_tab=assignment', 'crm-assignment'],
  ['/customer?workspace_tab=credit', 'customer-credit'],
  ['/customer?workspace_tab=leads', 'crm-leads'],
  ['/customer?workspace_tab=opportunities', 'crm-opportunities'],
  ['/customer?workspace_tab=pool', 'crm-pool'],
  ['/dashboard', 'dashboard'],
  ['/dye-batch', 'dye-batch'],
  ['/dye-batch?workspace_tab=recipes', 'dye-recipe'],
  ['/finance', 'finance'],
  ['/finance-report', 'finance-report'],
  ['/finance-report?workspace_tab=analysis', 'financial-analysis'],
  ['/finance-report?workspace_tab=templates', 'report-templates'],
  ['/fixed-assets', 'fixed-assets'],
  ['/fixed-assets?workspace_tab=budget', 'budget'],
  ['/fixed-assets?workspace_tab=cost', 'cost'],
  ['/fixed-assets?workspace_tab=currency', 'currency'],
  ['/fixed-assets?workspace_tab=fund', 'fund'],
  ['/inventory', 'inventory'],
  ['/inventory?workspace_tab=batches', 'inventory-batch'],
  ['/inventory?workspace_tab=five-dimension', 'five-dimension'],
  ['/logistics', 'logistics'],
  ['/logistics?workspace_tab=scanner', 'barcode-scanner'],
  ['/notification', 'notification'],
  ['/notification?workspace_tab=api-gateway', 'api-gateway'],
  ['/notification?workspace_tab=email', 'email'],
  ['/notification?workspace_tab=import', 'data-import'],
  ['/omni-audit?workspace_tab=logs', 'system-audit-log'],
  ['/omni-audit?workspace_tab=slow-query', 'system-slow-query'],
  ['/permissions?workspace_tab=data', 'data-permission'],
  ['/print-templates', 'print-templates'],
  ['/product', 'product'],
  ['/product?workspace_tab=greige', 'greige-fabrics'],
  ['/production', 'production'],
  ['/production?workspace_tab=capacity', 'capacity'],
  ['/production?workspace_tab=gantt', 'scheduling-gantt'],
  ['/production?workspace_tab=scheduling', 'scheduling'],
  ['/production?workspace_tab=shortage', 'material-shortage'],
  ['/purchase', 'purchase'],
  ['/purchase?workspace_tab=contracts', 'purchase-contract'],
  ['/purchase?workspace_tab=inspections', 'purchase-inspection'],
  ['/purchase?workspace_tab=prices', 'purchase-price'],
  ['/purchase?workspace_tab=receipts', 'purchase-receipt'],
  ['/purchase?workspace_tab=returns', 'purchase-return'],
  ['/quality', 'quality-standards'],
  ['/quotations', 'quotations'],
  ['/quotations/1', 'quotations-id'],
  ['/quotations/1/approval', 'quotations-id-approval'],
  ['/quotations/1/edit', 'quotations-id-edit'],
  ['/quotations/new', 'quotations-new'],
  ['/sales', 'sales'],
  ['/sales-analysis', 'sales-analysis'],
  ['/sales?workspace_tab=contracts', 'sales-contract'],
  ['/sales?workspace_tab=custom', 'custom-orders'],
  ['/sales?workspace_tab=returns', 'sales-returns'],
  ['/security/change-password', 'security-change-password'],
  ['/security/two-factor-setup', 'security-two-factor-setup'],
  ['/supplier?workspace_tab=evaluation', 'supplier-evaluation'],
  ['/system-update', 'system-update'],
  ['/system-update?workspace_tab=failover', 'admin-failover'],
  ['/system/profile', 'system-profile'],
  ['/users?workspace_tab=departments', 'departments'],
  ['/users?workspace_tab=security', 'security'],
  ['/voucher', 'voucher'],
  ['/voucher?workspace_tab=assist', 'assist-accounting'],
  ['/voucher?workspace_tab=periods', 'accounting-period'],
  ['/voucher?workspace_tab=subjects', 'account-subject'],
  ['/warehouse', 'warehouse'],
  ['/warehouse?workspace_tab=adjustment', 'inventory-adjustment'],
  ['/warehouse?workspace_tab=count', 'inventory-count'],
  ['/warehouse?workspace_tab=transfer', 'inventory-transfer'],
];

test.describe('页面加载冒烟（参数化合并）', () => {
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
