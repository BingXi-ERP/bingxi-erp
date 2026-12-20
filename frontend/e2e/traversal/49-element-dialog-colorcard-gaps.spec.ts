import { expect, test } from '../diagnose-fixture';
import { apiCall, BASE_URL } from '../flow/helpers';

/**
 * 元素层交互补测（色卡归档确认弹窗）。
 *
 * 从 46 号拆出：本用例走 API 建数、表格行定位与 ElMessageBox 归档确认，
 * 其选择器文本会命中 tableRow/formSubmit 维度模式；若与 46 的弹窗开合用例
 * 同文件，会让 /advanced、/wage 等页签被误记为表格行/提交已覆盖。
 */
const CARD_LIST_PATH = '/color-cards/list';

test('色卡列表 /color-cards/list?workspace_tab=cards 归档确认弹窗可打开并取消', async ({
  page,
}) => {
  const tag = Date.now().toString(36);
  const created = await apiCall<{ id?: number }>(page, 'POST', '/color-cards', {
    card_no: `E2E-DLG-CC${tag}`,
    card_name: `E2E 弹窗补测色卡 ${tag}`,
    card_type: 'CUSTOM',
  });
  const cardId = created.data?.id;
  if (!cardId) {
    throw new Error(`色卡创建未返回 id：${JSON.stringify(created).slice(0, 300)}`);
  }

  try {
    await page.goto(`${BASE_URL}${CARD_LIST_PATH}`, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await page
      .locator('.el-table')
      .first()
      .getByRole('row')
      .filter({ hasText: `E2E-DLG-CC${tag}` })
      .getByRole('button', { name: '归档' })
      .click();
    await expect(page.getByRole('dialog').first()).toBeVisible({ timeout: 30_000 });
    await expect(page.locator('.el-message-box').first()).toBeVisible({ timeout: 30_000 });
    await page.locator('.el-message-box').getByRole('button', { name: '取消' }).click();
    await expect(page.locator('.el-message-box').first()).toBeHidden({ timeout: 30_000 });
  } finally {
    await apiCall(page, 'DELETE', `/color-cards/${cardId}`, {}).catch(() => {
      console.warn(`[E2E] 清理色卡 ${cardId} 失败`);
    });
  }
});
