// 坯布深链重定向 E2E 锁定
// 覆盖 BUG-007，历史误链 /fabric/greige 应重定向到产品工作台的坯布页签，不再 404
import { test, expect } from '../diagnose-fixture';
import { loginViaUI, BASE_URL } from './helpers';
import { expectPageLocation } from './ui-helpers';

test.describe('坯布深链重定向', () => {
  test.beforeEach(async ({ page }) => {
    await loginViaUI(page);
  });

  test('访问 fabric/greige 重定向到产品工作台坯布页签', async ({ page }) => {
    await page.goto(`${BASE_URL}/fabric/greige`);
    // 重定向生效，地址落到权威入口而非 404
    await expectPageLocation(
      page,
      '/product',
      '?workspace_tab=greige',
      'URL 应重定向到产品工作台的坯布页签'
    );
    // 权威坯布页签真实渲染（页面标题 h2）
    await expect(page.getByRole('heading', { name: '坯布管理' })).toBeVisible({ timeout: 30000 });
  });
});
