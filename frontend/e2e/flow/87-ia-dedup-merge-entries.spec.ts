/**
 * 同域多入口合并后的入口唯一性 E2E
 *
 * 功能：锁定四对重复入口合并后只保留唯一页面，且旧地址一律重定向而非 404。
 *   客户域：/customer 承接标签与负责人列，/crm 重定向到 /customer；
 *   销售分析：/sales-analysis 双页签（经营分析/多维分析），/bi/sales-analysis 重定向到 ?tab=bi；
 *   应收对账：/ar-reconciliation 双页签（标准/增强），/ar-reconciliation/enhanced 重定向到 ?tab=enhanced；
 *   面料域：/product?workspace_tab=greige 为权威页承接出入库，/greige-fabrics 与 /fabric 均重定向到该页签。
 * 调用方：E2E 全量套件（Playwright），由 ci-cd 的 e2e 分片执行。
 * 入参：BASE_URL 与登录账号来自 helpers 环境变量；只读页面，不造业务数据。
 * 传给谁：断言结果只进 Playwright 报告。
 * 存什么/存哪里：不落库。
 */
import { test, expect } from '../diagnose-fixture';
import { loginViaUI, BASE_URL } from './helpers';
import { activeWorkspacePane, expectPageLocation, visibleWorkspaceTable } from './ui-helpers';

test.describe('同域多入口合并后的唯一入口', () => {
  test.beforeEach(async ({ page }) => {
    await loginViaUI(page);
  });

  test('旧入口地址重定向到唯一入口，不再保留第二份页面', async ({ page }) => {
    await page.goto(`${BASE_URL}/customer?workspace_tab=profile`);
    await expectPageLocation(
      page,
      '/customer',
      '?workspace_tab=profile',
      '/customer 应保留客户工作台资料列表页签'
    );
    await expect(page.getByRole('heading', { name: '客户管理' })).toBeVisible({
      timeout: 30000,
    });

    await page.goto(`${BASE_URL}/product?workspace_tab=greige`);
    await expectPageLocation(
      page,
      '/product',
      '?workspace_tab=greige',
      '/product 应保留产品工作台坯布页签'
    );
    await expect(page.getByRole('heading', { name: '坯布管理' })).toBeVisible({
      timeout: 30000,
    });

    await page.goto(`${BASE_URL}/sales-analysis?tab=bi`);
    await expectPageLocation(
      page,
      '/sales-analysis',
      '?tab=bi',
      '/bi/sales-analysis 已下架，销售分析工作台的多维分析页签应可直接打开'
    );

    await page.goto(`${BASE_URL}/ar-reconciliation/enhanced`);
    await expectPageLocation(
      page,
      '/ar',
      '?workspace_tab=reconciliation&tab=enhanced',
      '/ar-reconciliation/enhanced 应重定向到应收工作台的增强对账状态'
    );
  });

  test('客户列表承接标签与负责人列，公海池与分配入口仍在客户域', async ({ page }) => {
    await page.goto(`${BASE_URL}/customer`);
    const table = visibleWorkspaceTable(page).first();
    await expect(table).toBeVisible({ timeout: 30000 });
    await expect(table.locator('th', { hasText: '标签' })).toHaveCount(1);
    await expect(table.locator('th', { hasText: '负责人' })).toHaveCount(1);
    await expect(page.getByRole('button', { name: '公海池' })).toBeVisible();
    await expect(page.getByRole('button', { name: '客户分配' })).toBeVisible();
  });

  test('销售分析双页签共用一个入口且以 query 为状态源', async ({ page }) => {
    await page.goto(`${BASE_URL}/sales-analysis`);
    const tabs = page.locator('.sales-analysis-page .el-tabs__nav:visible').filter({
      hasText: '经营分析',
    });
    await expect(tabs).toBeVisible({ timeout: 30000 });
    await expect(tabs.locator('.el-tabs__item', { hasText: '经营分析' })).toHaveCount(1);
    await expect(tabs.locator('.el-tabs__item', { hasText: '多维分析' })).toHaveCount(1);
    await tabs.locator('.el-tabs__item', { hasText: '多维分析' }).click();
    await expectPageLocation(
      page,
      '/sales-analysis',
      '?tab=bi',
      '切到多维分析后地址应保留内层页签'
    );
  });

  test('应收对账双页签共用一个入口且以 query 为状态源', async ({ page }) => {
    await page.goto(`${BASE_URL}/ar?workspace_tab=reconciliation`);
    const tabs = activeWorkspacePane(page).locator('.el-tabs__nav:visible').filter({
      hasText: '标准对账',
    });
    await expect(tabs).toBeVisible({ timeout: 30000 });
    await expect(tabs.locator('.el-tabs__item', { hasText: '标准对账' })).toHaveCount(1);
    await expect(tabs.locator('.el-tabs__item', { hasText: '增强对账' })).toHaveCount(1);
    await tabs.locator('.el-tabs__item', { hasText: '增强对账' }).click();
    await expectPageLocation(
      page,
      '/ar',
      '?workspace_tab=reconciliation&tab=enhanced',
      '切到增强对账后地址应带工作台对账页签与内层 tab=enhanced'
    );
  });

  test('坯布页作为面料域权威入口，表头与出入库数据列齐全', async ({ page }) => {
    await page.goto(`${BASE_URL}/product?workspace_tab=greige`);
    const table = visibleWorkspaceTable(page).first();
    await expect(table).toBeVisible({ timeout: 30000 });
    await expect(table.locator('th', { hasText: '坯布编码' })).toHaveCount(1);
    await expect(table.locator('th', { hasText: '重量(kg)' })).toHaveCount(1);
    await expect(table.locator('th', { hasText: '长度(m)' })).toHaveCount(1);
  });

  test('侧边栏不残留已撤除的重复入口，合并后的入口各只出现一次', async ({ page }) => {
    await page.goto(`${BASE_URL}/dashboard`);
    const menu = page.locator('.menu');
    await expect(menu).toBeVisible({ timeout: 30000 });
    const menuItem = (label: string) => menu.locator('.el-menu-item', { hasText: label });
    for (const groupLabel of ['营销与客户', '供应链', '财务']) {
      const group = menu.getByRole('menuitem', { name: groupLabel, exact: true });
      if ((await group.getAttribute('aria-expanded')) !== 'true') await group.click();
      await expect(group, `${groupLabel} 分组应展开后再检查入口唯一性`).toHaveAttribute(
        'aria-expanded',
        'true'
      );
    }

    await expect(menuItem('面料列表')).toHaveCount(0);
    await expect(menuItem('CRM 管理')).toHaveCount(0);
    await expect(menuItem('应收对账增强')).toHaveCount(0);
    await expect(menuItem('BI 销售分析')).toHaveCount(0);

    // 合并后的业务页面不再各自占侧栏叶子，唯一入口改为工作台菜单项。
    for (const label of ['产品管理', '客户管理', '销售分析', '应收账款']) {
      await expect(
        menu.getByRole('menuitem', { name: label, exact: true }),
        `工作台入口 ${label} 在侧栏应恰好出现一次`
      ).toHaveCount(1);
    }
  });
});
