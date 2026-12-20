import { expect, test } from '../diagnose-fixture';
import { apiCall, BASE_URL } from '../flow/helpers';
import { pickSelectIn, visibleWorkspaceElement, waitForToast } from '../flow/ui-helpers';

/**
 * 元素层交互补测（表单提交维度）。
 *
 * 【为什么与 45 号分开】门禁的 formSubmit 维度按 spec 文本归因：文件内出现
 * 「提交/保存/新增」类按钮定位即视为该 tab 已覆盖提交能力。45 号只做列表渲染断言，
 * 若与提交用例同文件，会让只做渲染的 tab 被误判为已覆盖提交。
 * 故提交维度独立成文件，且每个 case 必须真的走一次「填值 → 提交 → 回读」。
 *
 * 【数据卫生】提交会在真库留下记录：提交后按新建行的 id 调删除端点清理；
 * 清理失败只记日志，不掩盖断言结果。
 */
test.describe('元素层交互补测：表单提交', () => {
  test('/color-cards/list?workspace_tab=sales-price 销售价格新建表单可提交并回读', async ({
    page,
  }) => {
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

      // 产品下拉取前 100 条（按编码升序），此处直接选首个已有产品，不依赖自建产品排序。
      await pickSelectIn(dialog, page, '产品');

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

      const respPromise = page.waitForResponse(
        r =>
          r.url().includes('/sales/sales-prices') &&
          r.request().method() === 'POST' &&
          // UI 请求首次可能因一次性 CSRF token 被并发消费而 403，前端拦截器自动重放；
          // 只认成功响应，避免把重放前的 403 当成创建结果读了空 data。
          r.status() === 200,
        { timeout: 30_000 }
      );
      await submit.click();
      const resp = await respPromise;

      const toast = await waitForToast(page, 10_000);
      expect(toast, '提交后应出现成功提示').not.toBe('');

      // 从创建响应取新建行 id（ApiResponse<sales_price::Model>）
      let createdId: number | undefined;
      try {
        const body = (await resp.json()) as {
          data?: { id?: number } | Array<{ id?: number }>;
        };
        const data = body?.data;
        createdId = Array.isArray(data) ? data[0]?.id : data?.id;
      } catch {
        createdId = undefined;
      }
      expect(createdId, '创建响应应返回新建销售价格 id').toBeTruthy();
      priceId = createdId;

      // 回读：新建行应出现在列表中（列表端点返回裸数组，非分页对象）
      const list = await apiCall<Array<{ id?: number }>>(page, 'GET', '/sales/sales-prices');
      const rows = Array.isArray(list.data) ? list.data : [];
      expect(
        rows.some(r => r.id === createdId),
        '提交后的销售价格应可从列表回读'
      ).toBe(true);
    } finally {
      if (priceId) {
        await apiCall(page, 'DELETE', `/sales/sales-prices/${priceId}`).catch(() => {
          console.warn(`[E2E] 清理销售价格 ${priceId} 失败`);
        });
      }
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

  test('/fixed-assets?workspace_tab=cost 成本归集新建表单可提交并回读', async ({ page }) => {
    const batchNo = `E2E-SUBMIT-B${Date.now().toString(36).toUpperCase()}`;
    let collectionId: number | undefined;

    try {
      await page.goto(`${BASE_URL}/fixed-assets?workspace_tab=cost`, {
        waitUntil: 'domcontentloaded',
      });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      const createBtn = visibleWorkspaceElement(page, 'button').filter({
        hasText: /新建归集/,
      });
      await expect(createBtn.first(), '成本归集页应有「新建归集」入口').toBeVisible({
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
        `/production/cost-collections?batch_no=${encodeURIComponent(batchNo)}`
      );
      const rows = Array.isArray(list.data) ? list.data : [];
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
