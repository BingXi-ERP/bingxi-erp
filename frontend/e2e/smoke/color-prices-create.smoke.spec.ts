import { test, expect } from '../diagnose-fixture';
import { gotoWithRetry } from './_goto';

test.describe('color-prices create 页面冒烟测试', () => {
  test('页面加载', async ({ page }) => {
    await gotoWithRetry(page, '/color-prices/create');
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await expect(
      page
        .locator(
          '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, canvas, .echarts, .el-result, .error-page, .el-empty'
        )
        .first()
    ).toBeAttached({ timeout: 30_000 });
  });

  test('非法数值在提交时被拦截且不发送创建请求', async ({ page }) => {
    const createRequests: string[] = [];
    page.on('request', request => {
      if (
        request.method() === 'POST' &&
        new URL(request.url()).pathname.endsWith('/api/v1/erp/color-prices')
      ) {
        createRequests.push(request.url());
      }
    });

    const invalidCases = [
      { placeholder: '产品 ID', value: 'abc', expectedMessage: '产品 ID必须是数字' },
      { placeholder: '产品 ID', value: '   ', expectedMessage: '产品 ID不能为空' },
      { placeholder: '色号 ID', value: '1.5', expectedMessage: '色号 ID最多 0 位小数' },
      { placeholder: '基础价', value: 'abc', expectedMessage: '基础价必须是数字' },
      { placeholder: '基础价', value: '1e-3', expectedMessage: '基础价必须是数字' },
      { placeholder: '基础价', value: '0x10', expectedMessage: '基础价必须是数字' },
      {
        placeholder: '可选：客户专属价对应的客户 ID',
        value: 'abc',
        expectedMessage: '客户 ID必须是数字',
      },
      {
        placeholder: '可选：阶梯价起订量',
        value: '-1',
        expectedMessage: '起订量不能小于 0',
      },
      { placeholder: '可选：阶梯价上限', value: '9.999', expectedMessage: '限订量最多 2 位小数' },
    ];

    for (const invalidCase of invalidCases) {
      await gotoWithRetry(page, '/color-prices/create');
      const form = page.getByRole('form', { name: '色卡价格创建表单' });
      await expect(form).toBeVisible({ timeout: 30_000 });
      await form.getByPlaceholder('产品 ID', { exact: true }).fill('2');
      await form.getByPlaceholder('色号 ID', { exact: true }).fill('3');
      await form.getByPlaceholder('基础价', { exact: true }).fill('15.50');
      await form.getByPlaceholder('选择生效日期', { exact: true }).fill('2026-11-29');
      const field = form.getByPlaceholder(invalidCase.placeholder, { exact: true });
      await field.fill(invalidCase.value);

      await form.getByRole('button', { name: '立即创建', exact: true }).click();

      const formItem = field.locator(
        'xpath=ancestor::div[contains(concat(" ", normalize-space(@class), " "), " el-form-item ")][1]'
      );
      await expect(formItem.locator('.el-form-item__error')).toHaveCount(1);
      await expect(formItem.locator('.el-form-item__error')).toHaveText(
        invalidCase.expectedMessage
      );
      await expect(formItem.locator('.el-form-item__error')).toBeVisible();
      expect(
        createRequests,
        `${invalidCase.placeholder}=${invalidCase.value} 不得提交`
      ).toHaveLength(0);
    }
  });
});
