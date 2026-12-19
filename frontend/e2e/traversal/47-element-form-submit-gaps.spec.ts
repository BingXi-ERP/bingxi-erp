import { expect, test } from '../diagnose-fixture';
import { apiCall, BASE_URL } from '../flow/helpers';
import { pickSelectIn, visibleWorkspaceElement, waitForToast } from '../flow/ui-helpers';

/**
 * 元素层交互补测（表单提交维度）。
 *
 * 【为什么与 45 号分开】门禁的 formSubmit 维度按 spec 文本归因：文件内出现
 * 「提交/保存/新增」类按钮定位即视为该 tab 已覆盖提交能力。45 号只做列表区渲染
 * 断言（不点按钮），若与提交用例同文件，会让只做渲染的 tab 被误判为已覆盖提交。
 * 故提交维度独立成文件，且每个 case 必须真的走一次「填值 → 提交 → 回读」，
 * 只数按钮不构成提交（会被门禁记成假覆盖）。
 *
 * 【数据卫生】提交会在真库留下记录：用例先经 API 建前置数据（产品/客户），
 * 提交后按新建行的 id 调删除端点清理；清理失败只记日志，不掩盖断言结果。
 */
const PRODUCT_NAME = 'E2E-提交补测产品';

async function ensureProduct(page: import('@playwright/test').Page): Promise<number> {
  // 后端 CreateProductRequest 的字段名是 name / code（前端 api/product.ts 的
  // product_name / product_code 是 UI 侧模型名，请求边界才做映射），此处直发 API，
  // 必须用后端契约字段名。
  const created = await apiCall<{ id?: number }>(page, 'POST', '/products', {
    code: `E2E-SUBMIT-${Date.now().toString(36).toUpperCase()}`,
    name: PRODUCT_NAME,
    unit: 'm',
  });
  const id = created.data?.id;
  if (!id) throw new Error('创建前置产品失败：响应无 id');
  return id;
}

test.describe('元素层交互补测：表单提交', () => {
  test('/color-cards/list?workspace_tab=sales-price 销售价格新建表单可提交并回读', async ({
    page,
  }) => {
    const productId = await ensureProduct(page);
    let priceId: number | undefined;

    try {
      await page.goto(`${BASE_URL}/color-cards/list?workspace_tab=sales-price`, {
        waitUntil: 'domcontentloaded',
      });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      const createBtn = visibleWorkspaceElement(page, 'button').filter({
        hasText: /新建价格|新增价格/,
      });
      await expect(createBtn.first(), '销售价格页应有「新建价格」入口').toBeVisible({
        timeout: 30_000,
      });
      await createBtn.first().click();

      const dialog = page.locator('.el-dialog:visible').last();
      await dialog.waitFor({ state: 'visible', timeout: 30_000 });

      // 产品为必填：按 form-item 精确 label 选中刚建的前置产品
      await pickSelectIn(dialog, page, '产品', { optionText: PRODUCT_NAME });

      // 价格与单位为必填；最小起订量与价格类型留空由后端默认
      // （label 为「销售价格」，用 form-item 精确锚定，避免命中「销售价格类型」）
      const priceInput = dialog
        .locator('.el-form-item')
        .filter({ hasText: /^销售价格/ })
        .locator('input')
        .first();
      await priceInput.fill('12.50');
      await pickSelectIn(dialog, page, '单位', { optionText: '米' });

      // 生效日期为必填且无默认值（币种 CNY / 价格类型 STANDARD 已预填）
      const effectiveDate = dialog
        .locator('.el-form-item')
        .filter({ hasText: /^生效日期/ })
        .locator('input')
        .first();
      await effectiveDate.fill('2026-01-15');
      await effectiveDate.press('Enter');
      // el-date-picker 的日期浮层在 Enter 后需自行收起，否则会遮挡后续提交按钮
      await page.waitForTimeout(300);

      const submit = dialog.getByRole('button', { name: /确定|保存|提交|立即创建/ }).last();
      await submit.waitFor({ state: 'visible', timeout: 10_000 });

      const created = page.waitForResponse(
        r => r.url().includes('/sales/sales-prices') && r.request().method() === 'POST',
        { timeout: 30_000 }
      );
      await submit.click();
      await created;

      const toast = await waitForToast(page, 10_000);
      expect(toast, '提交后应出现成功提示').not.toBe('');

      // 回读：新建行应出现在列表中（列表端点返回裸数组，非分页对象）
      const list = await apiCall<Array<{ id?: number; product_id?: number }>>(
        page,
        'GET',
        '/sales/sales-prices'
      );
      const rows = Array.isArray(list.data) ? list.data : (list.data?.items ?? []);
      const row = rows.find(r => r.product_id === productId && r.id !== undefined);
      expect(row, '提交后的销售价格应可从列表回读').toBeTruthy();
      priceId = row?.id;
    } finally {
      // 清理：先删本次新建的价格行，再删前置产品
      if (priceId) {
        await apiCall(page, 'DELETE', `/sales/sales-prices/${priceId}`).catch(() => {
          console.warn(`[E2E] 清理销售价格 ${priceId} 失败`);
        });
      }
      await apiCall(page, 'DELETE', `/products/${productId}`).catch(() => {
        console.warn(`[E2E] 清理前置产品 ${productId} 失败`);
      });
    }
  });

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

      // 账户编号与名称为必填；账户类型/币种/状态有默认值（cash/CNY/active），不必选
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

      // 回读：新建账户应出现在列表中（列表端点返回裸数组，非分页对象）
      const list = await apiCall<Array<{ id?: number; account_no?: string }>>(
        page,
        'GET',
        '/fund-management/accounts'
      );
      const rows = Array.isArray(list.data) ? list.data : (list.data?.items ?? []);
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

  test('/fixed-assets?workspace_tab=cost 成本归集新建表单可提交并回读', async ({ page }) => {
    const batchNo = `E2E-SUBMIT-B${Date.now().toString(36).toUpperCase()}`;
    let collectionId: number | undefined;

    try {
      await page.goto(`${BASE_URL}/fixed-assets?workspace_tab=cost`, {
        waitUntil: 'domcontentloaded',
      });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      const createBtn = visibleWorkspaceElement(page, 'button').filter({
        hasText: /新建成本归集/,
      });
      await expect(createBtn.first(), '成本归集页应有「新建成本归集」入口').toBeVisible({
        timeout: 30_000,
      });
      await createBtn.first().click();

      const dialog = page.locator('.el-dialog:visible').last();
      await dialog.waitFor({ state: 'visible', timeout: 30_000 });

      // 归集日期为必填（el-date-picker，value-format=YYYY-MM-DD）
      const dateInput = dialog
        .locator('.el-form-item', { hasText: '归集日期' })
        .locator('input')
        .first();
      await dateInput.fill('2026-01-15');
      await dateInput.press('Enter');
      // el-date-picker 的日期浮层在 Enter 后需自行收起，否则会遮挡后续提交按钮
      await page.waitForTimeout(300);

      // 批号用于回读定位（后端 CreateCostCollectionRequestDto.batch_no）
      await dialog
        .locator('.el-form-item', { hasText: '批号' })
        .locator('input')
        .first()
        .fill(batchNo);

      // 五个金额项为后端必填（NOT NULL 且参与 total_cost 求和）
      const amounts: ReadonlyArray<[string, string]> = [
        ['直接材料', '100.00'],
        ['直接人工', '50.00'],
        ['制造费用', '30.00'],
        ['加工费', '20.00'],
        ['染费', '10.00'],
      ];
      for (const [label, value] of amounts) {
        const input = dialog.locator('.el-form-item', { hasText: label }).locator('input').first();
        await input.fill(value);
        await input.blur();
      }

      const submit = dialog.getByRole('button', { name: /确定|保存|提交/ }).last();
      await submit.waitFor({ state: 'visible', timeout: 10_000 });

      const created = page.waitForResponse(
        r => r.url().includes('/cost-collections') && r.request().method() === 'POST',
        { timeout: 30_000 }
      );
      await submit.click();
      await created;

      const toast = await waitForToast(page, 10_000);
      expect(toast, '提交后应出现成功提示').not.toBe('');

      // 回读：新建归集应出现在列表中（列表端点返回裸数组，非分页对象）
      const list = await apiCall<Array<{ id?: number; batch_no?: string }>>(
        page,
        'GET',
        '/production/cost-collections'
      );
      const rows = Array.isArray(list.data) ? list.data : (list.data?.items ?? []);
      const row = rows.find(r => r.batch_no === batchNo && r.id !== undefined);
      expect(row, '提交后的成本归集应可从列表回读').toBeTruthy();
      collectionId = row?.id;
    } finally {
      if (collectionId) {
        await apiCall(page, 'DELETE', `/production/cost-collections/${collectionId}`).catch(() => {
          console.warn(`[E2E] 清理成本归集 ${collectionId} 失败`);
        });
      }
    }
  });
});
