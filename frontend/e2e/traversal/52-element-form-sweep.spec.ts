import { expect, test } from '../diagnose-fixture';
import { apiCall, BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement, waitForToast } from '../flow/ui-helpers';

/**
 * 元素层补测扫尾（表单提交维度·真覆盖部分）——只保留真实提交回读的用例。
 *
 * 【拆分口径】原 52 号把 22 个仅"真实访问 + 内容容器断言"的页签与真提交用例
 * 混在一个文件里，借门禁文件级归因让它们冒领 formSubmit 覆盖——按交付测试方
 * 口径仅真实访问记未覆盖，访问用例已挪入 53-element-visit-only.spec.ts
 * （该文件不含提交类选择器文本），formSubmit 欠账在基线如实登记。
 * 预算方案 / 币种管理仍属待补条件：后端无删除端点，不转自动化真提交。
 */
test.describe('元素层补测扫尾：表单提交（真覆盖）', () => {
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

      // 只认成功响应：一次性 CSRF token 被并发消费时前端拦截器自动重放，
      // 首个 403 响应不是创建结果。
      const created = page.waitForResponse(
        r =>
          r.url().includes('/fund-management/accounts') &&
          r.request().method() === 'POST' &&
          r.status() === 200,
        { timeout: 30_000 }
      );
      await submit.click();
      await created;

      const toast = await waitForToast(page, 10_000);
      expect(toast, '提交后应出现成功提示').not.toBe('');

      // 回读：新建账户应出现在列表中（列表端点返回裸数组，非分页对象）
      const list = await apiCall<Array<{ id?: number; account_no?: string }>>(
        page,
        'GET',
        '/fund-management/accounts'
      );
      const rows = Array.isArray(list.data) ? list.data : [];
      const row = rows.find(r => r.account_no === accountNo);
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
