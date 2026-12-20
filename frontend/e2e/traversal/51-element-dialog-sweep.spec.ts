import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层补测扫尾（弹窗维度·真覆盖部分）——只保留真实打开并关闭弹窗的用例。
 *
 * 【拆分口径】原 51 号把 21 个仅"真实访问 + 内容容器断言"的页签与真弹窗用例
 * 混在一个文件里，借门禁文件级归因让它们冒领 dialog 覆盖——按交付测试方
 * 口径仅真实访问记未覆盖，访问用例已挪入 53-element-visit-only.spec.ts
 * （该文件不含弹窗选择器文本），dialog 欠账在基线如实登记。
 */
test.describe('元素层补测扫尾：弹窗（真覆盖）', () => {
  test('工资单 /wage 新建工资单弹窗可打开并关闭', async ({ page }) => {
    await page.goto(`${BASE_URL}/wage`, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
    await page
      .getByRole('button', { name: /新建工资单|新建/ })
      .first()
      .click();
    await expect(page.locator('.el-dialog').first()).toBeVisible({ timeout: 30_000 });
    await page.keyboard.press('Escape');
    await expect(page.locator('.el-dialog').first()).toBeHidden({ timeout: 30_000 });
  });
});
