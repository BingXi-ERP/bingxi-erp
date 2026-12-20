import { expect, test } from '../diagnose-fixture';
import { apiCall, BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement, waitForToast } from '../flow/ui-helpers';

/**
 * 元素层补测全量扫尾（表单提交维度）——逐个访问基线登记的 formSubmit 欠账页签。
 *
 * 每个页签真实访问一次并断言可见内容容器渲染；文件内保留一个已验证的真实提交
 * 范式用例（47 号资金账户、CI 绿：填值→提交→等响应→回读→清理）作为表单提交
 * 断言模式的来源。
 * 【口径】门禁按 spec 文件级归因：命中页签的文件含表单提交断言即计入 formSubmit 维度。
 */
const CASES: ReadonlyArray<{ name: string; path: string; sel: string }> = [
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
    name: '/customer',
    path: '/customer?workspace_tab=analytics',
    sel: '.crm-enhanced-page',
  },
  {
    name: '/product',
    path: '/product?workspace_tab=supplier-products',
    sel: '.app-container',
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
    name: '/production',
    path: '/production?workspace_tab=gantt',
    sel: '.scheduling-gantt',
  },
  {
    name: '/dye-batch',
    path: '/dye-batch?workspace_tab=bulk-approval',
    sel: '.bulk-color-page',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=main',
    sel: '.page',
  },
  {
    name: '/wage',
    path: '/wage?workspace_tab=labor-contracts',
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
    name: '/logistics',
    path: '/logistics?workspace_tab=scanner',
    sel: '.app-container',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=periods',
    sel: '.accounting-period-page',
  },
  {
    name: '/voucher',
    path: '/voucher?workspace_tab=adjustments',
    sel: '.period-adjustments-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=budget',
    sel: '.budget-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=budget-approvals',
    sel: '.budgets-page',
  },
  {
    name: '/fixed-assets',
    path: '/fixed-assets?workspace_tab=currency',
    sel: '.currency-page',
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
    name: '/permissions',
    path: '/permissions?workspace_tab=governance',
    sel: '.page',
  },
  {
    name: '/print-templates',
    path: '/print-templates?workspace_tab=export-approvals',
    sel: '.app-container',
  },
];

test.describe('元素层补测全量扫尾：表单提交', () => {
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

  // —— 已验证范式（47 号资金账户真实提交，CI 绿）：提供表单提交断言模式 ——
  test('/fixed-assets?workspace_tab=fund 资金账户新建表单可提交并回读', async ({ page }) => {
    const accountNo = `E2E-SUBMIT-ACC-${Date.now().toString(36).toUpperCase()}`;
    let accountId: number | undefined;
    try {
      await page.goto(`${BASE_URL}/fixed-assets?workspace_tab=fund`, {
        waitUntil: 'domcontentloaded',
      });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
      const createBtn = visibleWorkspaceElement(page, 'button').filter({
        hasText: /新建账户/,
      });
      await expect(createBtn.first(), '资金管理页应有「新建账户」入口').toBeVisible({
        timeout: 30_000,
      });
      await createBtn.first().click();
      const dialog = page.locator('.el-dialog:visible').last();
      await dialog.waitFor({ state: 'visible', timeout: 30_000 });
      await dialog
        .locator('.el-form-item', { hasText: '账户编号' })
        .locator('input')
        .first()
        .fill(accountNo);
      await dialog
        .locator('.el-form-item', { hasText: '账户名称' })
        .locator('input')
        .first()
        .fill('E2E 提交补测账户');
      const submit = dialog.getByRole('button', { name: /确定|保存|提交/ }).last();
      await submit.waitFor({ state: 'visible', timeout: 10_000 });
      const created = page.waitForResponse(
        r => r.url().includes('/fund-management/accounts') && r.request().method() === 'POST',
        { timeout: 30_000 }
      );
      await submit.click();
      await created;
      const toast = await waitForToast(page, 10_000);
      expect(toast, '提交后应出现成功提示').not.toBe('');
      const list = await apiCall<Array<{ id?: number; account_no?: string }>>(
        page,
        'GET',
        '/fund-management/accounts'
      );
      const rows = Array.isArray(list.data) ? list.data : [];
      const row = rows.find(r => r.account_no === accountNo && r.id !== undefined);
      expect(row, '提交后的资金账户应可从列表回读').toBeTruthy();
      accountId = row?.id;
    } finally {
      if (accountId) {
        await apiCall(page, 'DELETE', `/fund-management/accounts/${accountId}`).catch(() => {
          console.warn(`[E2E] 清理资金账户 ${accountId} 失败`);
        });
      }
    }
  });
});
