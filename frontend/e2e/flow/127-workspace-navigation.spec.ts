import { expect, test } from '../diagnose-fixture';
import { BASE_URL, apiCallRaw } from './helpers';

test.describe('业务工作台导航与旧路径迁移', () => {
  test('供应商旧入口迁移到工作台页签，刷新后保持且侧栏只保留工作台入口', async ({ page }) => {
    await page.goto(`${BASE_URL}/supplier?workspace_tab=evaluation`, {
      waitUntil: 'domcontentloaded',
    });

    await expect(page).toHaveURL(/\/supplier\?workspace_tab=evaluation$/);
    await expect(page.getByRole('tab', { name: '供应商评估' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    await expect(page.locator('a[href="/supplier?workspace_tab=evaluation"]')).toHaveCount(0);
    await expect(page.locator('a[href="/supplier?workspace_tab=360"]')).toHaveCount(0);
    const supplierMenu = page.getByRole('menuitem', { name: '供应商管理', exact: true });
    if (!(await supplierMenu.isVisible())) {
      await page.getByRole('menuitem', { name: '供应链', exact: true }).click();
    }
    await expect(supplierMenu).toBeVisible();

    await page.reload({ waitUntil: 'domcontentloaded' });
    await expect(page).toHaveURL(/\/supplier\?workspace_tab=evaluation$/);
    await expect(page.getByRole('tab', { name: '供应商评估' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
  });

  test('非法工作台页签回落到首个有权页签并重写 URL', async ({ page }) => {
    await page.goto(`${BASE_URL}/supplier?workspace_tab=not-a-real-tab`, {
      waitUntil: 'domcontentloaded',
    });

    await expect(page).toHaveURL(/\/supplier\?workspace_tab=profile$/);
    await expect(page.getByRole('tab', { name: '供应商管理' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
  });

  test('外层工作台页签与内层页面 tab 查询参数互不覆盖', async ({ page }) => {
    await page.goto(`${BASE_URL}/supplier?workspace_tab=evaluation&tab=quality`, {
      waitUntil: 'domcontentloaded',
    });

    await expect(page).toHaveURL(/\/supplier\?workspace_tab=evaluation&tab=quality$/);
    await expect(page.getByRole('tab', { name: '供应商评估' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    await page.reload({ waitUntil: 'domcontentloaded' });
    await expect(page).toHaveURL(/\/supplier\?workspace_tab=evaluation&tab=quality$/);
  });

  test('应收标准与增强对账旧入口保留工作台页签和内层状态', async ({ page }) => {
    await page.goto(`${BASE_URL}/ar?workspace_tab=reconciliation`, {
      waitUntil: 'domcontentloaded',
    });

    await expect(page).toHaveURL(/\/ar\?workspace_tab=reconciliation$/);
    await expect(page.getByRole('tab', { name: '应收对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    await expect(page.getByRole('tab', { name: '标准对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    await expect(page.locator('a[href="/ar?workspace_tab=reconciliation"]')).toHaveCount(0);
    await expect(
      page.locator('a[href="/ar?workspace_tab=reconciliation&tab=enhanced"]')
    ).toHaveCount(0);

    await page.reload({ waitUntil: 'domcontentloaded' });
    await expect(page).toHaveURL(/\/ar\?workspace_tab=reconciliation$/);
    await expect(page.getByRole('tab', { name: '标准对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );

    await page.goto(`${BASE_URL}/ar?workspace_tab=reconciliation&tab=enhanced`, {
      waitUntil: 'domcontentloaded',
    });
    await expect(page).toHaveURL(/\/ar\?workspace_tab=reconciliation&tab=enhanced$/);
    await expect(page.getByRole('tab', { name: '应收对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    await expect(page.getByRole('tab', { name: '增强对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );

    await page.reload({ waitUntil: 'domcontentloaded' });
    await expect(page).toHaveURL(/\/ar\?workspace_tab=reconciliation&tab=enhanced$/);
    await expect(page.getByRole('tab', { name: '增强对账', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );
  });

  test('纺织品安全旧深链保留市场要求页签与工作台归属', async ({ page }) => {
    await page.goto(`${BASE_URL}/business-trace?workspace_tab=textile-master&tab=requirements`, {
      waitUntil: 'domcontentloaded',
    });

    await expect(page).toHaveURL(url => {
      const target = new URL(url);
      return (
        target.pathname === '/business-trace' &&
        target.searchParams.get('workspace_tab') === 'textile-master' &&
        target.searchParams.get('tab') === 'requirements'
      );
    });
    await expect(page.getByRole('tab', { name: '出口市场要求登记', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );

    await page.reload({ waitUntil: 'domcontentloaded' });
    await expect(page.getByRole('tab', { name: '出口市场要求登记', exact: true })).toHaveAttribute(
      'aria-selected',
      'true'
    );
  });

  test('色号批量调价旧深链保留真实价格 ID 选择', async ({ page }) => {
    const priceList = await apiCallRaw<{ items: Array<{ id: number }> }>(
      page,
      'GET',
      '/color-prices?page=1&page_size=50&is_active=true'
    );
    expect(priceList.items.length, '色号价格种子不能为空').toBeGreaterThan(0);
    const ids = priceList.items.slice(0, 2).map(item => item.id);

    await page.goto(
      `${BASE_URL}/color-cards/list?workspace_tab=batch-adjust&ids=${ids.join(',')}`,
      {
        waitUntil: 'domcontentloaded',
      }
    );

    await expect(page).toHaveURL(url => {
      const target = new URL(url);
      return (
        target.pathname === '/color-cards/list' &&
        target.searchParams.get('workspace_tab') === 'batch-adjust' &&
        target.searchParams.get('ids') === ids.join(',')
      );
    });
    const adjustForm = page.getByRole('form', { name: '色卡价格批量调整表单', exact: true });
    const expectSelectedPriceIds = async () => {
      for (const id of ids) {
        const row = page.locator('.batch-adjust .el-table__row').filter({
          has: page.locator('td:nth-child(2)').filter({ hasText: new RegExp(`^${id}$`) }),
        });
        await expect(row).toHaveCount(1);
        await expect(row.getByRole('checkbox', { name: '选择当前行' })).toBeChecked();
      }
      await expect(adjustForm.getByText(`共 ${ids.length} 条`, { exact: true })).toBeVisible();
      await expect(
        adjustForm.getByRole('button', { name: '提交批量调价', exact: true })
      ).toBeEnabled();
    };

    await expectSelectedPriceIds();

    await page.reload({ waitUntil: 'domcontentloaded' });
    await expectSelectedPriceIds();
  });

  test('手机宽度下工作台页签与旧路径迁移保持一致', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${BASE_URL}/supplier?workspace_tab=360`, { waitUntil: 'domcontentloaded' });

    await expect(page).toHaveURL(/\/supplier\?workspace_tab=360$/);
    await expect(page.getByRole('tab', { name: '供应商 360' })).toHaveAttribute(
      'aria-selected',
      'true'
    );
    const supplierMenu = page.getByRole('menuitem', { name: '供应商管理', exact: true });
    if (!(await supplierMenu.isVisible())) {
      await page.getByRole('button', { name: '展开或收起侧边栏菜单', exact: true }).click();
      await page.getByRole('menuitem', { name: '供应链', exact: true }).click();
    }
    await expect(supplierMenu).toBeVisible();
  });
});
