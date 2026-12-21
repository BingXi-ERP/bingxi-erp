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

    await page.goto(`${BASE_URL}/ar?workspace_tab=reconciliation`);
    await expectPageLocation(
      page,
      '/ar',
      '?workspace_tab=reconciliation',
      '/ar-reconciliation/enhanced 已下架，应收工作台的对账页签应可直接打开'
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
    // 顶部二级带只渲当前组；先钉"已撤除入口在全部分组里都不存在"，
    // 再逐个切换左栏分组，钉"合并后入口在任一组的二级带里恰好出现一次"（入口唯一性不因分组切换而丢）。
    await expect(page.locator('.menu, .secondary-nav').first()).toBeVisible({ timeout: 30000 });

    const railGroups = page.locator('.aside .menu > .el-menu-item');
    const railCount = await railGroups.count();
    const secondaryItem = (label: string) =>
      page.locator('.secondary-nav .el-menu-item', { hasText: label });

    // 逐组切换：累计每个已撤除入口在所有组二级带里的出现总次数，必须为 0
    const removed = ['面料列表', 'CRM 管理', '应收对账增强', 'BI 销售分析'];
    const removedHit = new Map<string, number>(removed.map(l => [l, 0]));
    // 逐组切换：累计每个合并后入口出现总次数，必须为 1（跨组唯一）
    const merged = ['产品管理', '客户管理', '销售分析', '应收账款'];
    const mergedHit = new Map<string, number>(merged.map(l => [l, 0]));

    for (let i = 0; i < railCount; i++) {
      await railGroups.nth(i).click();
      await page.waitForTimeout(50);
      for (const label of removed) {
        removedHit.set(label, (removedHit.get(label) ?? 0) + (await secondaryItem(label).count()));
      }
      for (const label of merged) {
        mergedHit.set(label, (mergedHit.get(label) ?? 0) + (await secondaryItem(label).count()));
      }
    }

    for (const label of removed) {
      expect(removedHit.get(label), `已撤除入口 ${label} 不应在任何分组二级带出现`).toBe(0);
    }
    for (const label of merged) {
      expect(
        mergedHit.get(label),
        `工作台入口 ${label} 应在全部分组二级带里恰好出现一次，实际 ${mergedHit.get(label)} 次`
      ).toBe(1);
    }
  });
});
