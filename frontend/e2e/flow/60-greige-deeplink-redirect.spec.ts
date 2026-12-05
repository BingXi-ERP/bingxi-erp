// 坯布工作台深链 E2E 锁定
// /fabric/greige 已下架，产品工作台的坯布页签必须可直接承载该业务深链。
import { test, expect } from '../diagnose-fixture';
import { loginViaUI, BASE_URL } from './helpers';
import { expectPageLocation } from './ui-helpers';

test.describe('坯布工作台深链', () => {
  test.beforeEach(async ({ page }) => {
    await loginViaUI(page);
  });

  test('坯布业务深链落在产品工作台坯布页签', async ({ page }) => {
    await page.goto(`${BASE_URL}/product?workspace_tab=greige`);
    // 权威入口直接承载坯布业务深链，不落 404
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
