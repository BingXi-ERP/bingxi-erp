import { expect, test } from '../diagnose-fixture';
import { apiCall } from '../flow/helpers';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层交互补测（弹窗维度）。
 *
 * 与 45-element-row-form-gaps.spec.ts 分开，避免一个文件命中多个 tab 时把弹窗断言
 * 跨 tab 误判为已覆盖。这里只覆盖页面自身有明确新建弹窗入口的 tab：
 *   - /advanced：顶层「报表订阅」内置 tab 的「新建订阅」弹窗（primary 入口）
 *   - /dye-batch?workspace_tab=lab-dip：打样管理的「新建打样通知」弹窗
 *   - /wage：工资单的「新建工资单」弹窗
 * 只开合不提交，避免真库写数据；断言 el-dialog 真实渲染并可见，按 Escape 关闭。
 */
const CASES = [
  {
    name: '高级设置-报表订阅',
    path: '/advanced',
    tab: '报表订阅',
    trigger: '新建订阅',
  },
  {
    name: '打样管理',
    path: '/dye-batch?workspace_tab=lab-dip',
    trigger: '新建打样通知',
  },
  {
    name: '工资单',
    path: '/wage',
    trigger: '新建工资单',
  },
] as const;

test.describe('元素层交互补测：弹窗开合', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 弹窗可打开并关闭`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      if ('tab' in c && c.tab) {
        await page.getByRole('tab', { name: c.tab }).click();
      }
      await page.getByRole('button', { name: c.trigger }).click();
      await expect(page.locator('.el-dialog').first()).toBeVisible({ timeout: 30_000 });
      await page.keyboard.press('Escape');
      await expect(page.locator('.el-dialog').first()).toBeHidden({ timeout: 30_000 });
    });
  }
});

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

  await apiCall(page, 'DELETE', `/color-cards/${cardId}`, {});
});
