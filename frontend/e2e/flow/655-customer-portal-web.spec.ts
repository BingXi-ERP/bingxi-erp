// 655 客户门户 Web 面接线回归：/portal 路由树、角色准入守卫、门户列表与详情真实渲染。
//
// 背景：后端 /customer-portal/* 十条读端点早已注册且被 520/653 以 API 级用例覆盖，
// 但前端既无 API 层也无页面（体检台账 A 类半成品）。本支补上 src/api/customer-portal.ts、
// PortalLayout、七个门户页面与路由守卫准入，本用例锁住的是「UI 真的把那些端点接上了」，
// 而不是重复 520 的接口断言。
//
// 被锁住的行为：
//   1) customer 账号经 UI 登录后，守卫把员工面访问改写到 /portal（客户账号没有任何员工
//      权限码，留在 /dashboard 只会逐屏 403）；
//   2) 门户导航渲染 7 个入口，且不出现员工端 MainLayout 的侧边栏；
//   3) 概览三张卡取自 GET /customer-portal/dashboard 的真实响应（订单数覆盖本用例造的单据）；
//   4) 订单列表行来自 GET /customer-portal/orders，单号与金额是后端原值的渲染，前端不造行；
//   5) 点单号进详情走 GET /customer-portal/sales-orders/{id}，展示同一条记录；
//   6) 空数据的门户页（退货/收款/对账）如实显示空态，不用假行填空；
//   7) 员工账号访问 /portal 被守卫按越权引导到 /403（前端引导，后端另有 require_portal_customer 双门）。
//
// 无 mock、无 route 拦截、无 test.skip、无放宽断言。造数在 beforeAll 建、afterAll 删。
import { test, expect, type Page } from '../diagnose-fixture';
import {
  apiCallRaw,
  BASE_URL,
  ensureTestEntities,
  genCode,
  getCtx,
  loginViaUI,
  testPassword,
} from './helpers';

type Row = Record<string, unknown>;

const customerIds: number[] = [];
const orderIds: number[] = [];
const userIds: number[] = [];

function positiveId(id: unknown, subject: string): number {
  const num = Number(id);
  expect(Number.isSafeInteger(num) && num > 0, `${subject} 应返回正整数 id`).toBe(true);
  return num;
}

async function createCustomer(admin: Page, tag: string): Promise<number> {
  const row = await apiCallRaw<Row>(admin, 'POST', '/crm/customers', {
    customer_name: `门户Web客户${tag}`,
    customer_type: 'wholesale',
    status: 'active',
    credit_limit: '1000',
  });
  return positiveId(row.id, `门户Web客户${tag} 建档`);
}

async function createOrder(
  admin: Page,
  customerId: number,
  productId: number,
  tag: string
): Promise<{ id: number; order_no: string; total_amount: string }> {
  const row = await apiCallRaw<Row>(admin, 'POST', '/sales/orders', {
    customer_id: customerId,
    order_date: new Date().toISOString(),
    items: [{ product_id: productId, quantity: 2, unit_price: '45.00' }],
    remarks: `门户Web链路 ${tag}`,
  });
  const orderNo = String(row.order_no ?? '');
  expect(orderNo.length > 0, `门户Web链路 ${tag} 建单应返回 order_no`).toBe(true);
  return {
    id: positiveId(row.id, '门户Web建单'),
    order_no: orderNo,
    total_amount: String(row.total_amount ?? ''),
  };
}

async function findRoleId(admin: Page, code: string): Promise<number> {
  const resp = await apiCallRaw<{ roles?: Array<Row & { code?: string }> }>(
    admin,
    'GET',
    '/roles?page=1&page_size=100'
  );
  const hit = (resp.roles ?? []).find(r => r.code === code);
  expect(hit, `${code} 角色应存在——后端种子或 global-setup 幂等补建`).toBeTruthy();
  return positiveId(hit?.id, `${code} 角色行`);
}

async function createPortalUser(
  admin: Page,
  username: string,
  roleId: number,
  customerId: number
): Promise<void> {
  const row = await apiCallRaw<Row>(admin, 'POST', '/users', {
    username,
    password: testPassword(),
    role_id: roleId,
    customer_id: customerId,
  });
  const id = positiveId(row.id, `门户账号 ${username}`);
  userIds.push(id);
  expect(Number(row.customer_id), '用户写口应回读绑定归属').toBe(customerId);
}

test.describe.serial('655 客户门户 Web 面（守卫准入 + 列表详情真实渲染）', () => {
  const tag = genCode('655P');
  const username = genCode('web655cust');
  let customerId = 0;
  let orderNo = '';
  let orderId = 0;
  let orderTotal = '';

  test.beforeAll(async ({ browser }) => {
    const context = await browser.newContext();
    try {
      const admin = await context.newPage();
      await loginViaUI(admin, undefined, undefined, true);
      await ensureTestEntities(admin);
      const productId = getCtx().productIds[0];
      expect(productId, 'ensureTestEntities 应备好产品').toBeTruthy();

      customerId = await createCustomer(admin, tag.slice(0, 8));
      customerIds.push(customerId);
      const order = await createOrder(admin, customerId, productId, tag);
      orderIds.push(order.id);
      orderNo = order.order_no;
      orderId = order.id;
      orderTotal = order.total_amount;

      const customerRoleId = await findRoleId(admin, 'customer');
      await createPortalUser(admin, username, customerRoleId, customerId);
    } finally {
      await context.close();
    }
  });

  test('customer 账号登录后守卫改写员工面，落到 /portal 且渲染 7 个门户导航', async ({ page }) => {
    // force 清旧会话：worker 预置的是员工态，不强制重登会沿用他人 cookie。
    await loginViaUI(page, username, testPassword(), true);
    await page.goto(`${BASE_URL}/dashboard`);

    // 客户账号没有任何员工权限码，守卫应把它引导进门户，而不是留在必然 403 的员工首页。
    await expect(page, 'customer 账号访问员工首页应被引导进门户').toHaveURL(/\/portal/);

    const navItems = page.locator('.portal-nav .el-menu-item');
    await expect(navItems.first(), '门户导航应渲染').toBeVisible({ timeout: 30_000 });
    await expect(navItems, '门户导航应有 7 个入口').toHaveCount(7);

    // 门户布局与员工端 MainLayout 完全分离：不得出现员工侧边栏。
    await expect(page.locator('.main-layout, .el-aside'), '门户页面不应渲染员工端布局').toHaveCount(
      0
    );
  });

  // fixture 每个 test 都从 worker 的 storageState（员工账号）新建 context，
  // test1 的 customer 登录只在它自己的 context 内生效、不写回会话态文件。
  // 故 customer 侧各用例开头必须强制重登 customer，否则守卫会把员工身份弹回
  // 员工仪表盘，门户端点从未发出（表现为 waitForResponse 超时）。
  async function loginCustomer(page: Page): Promise<void> {
    await loginViaUI(page, username, testPassword(), true);
  }

  test('概览三卡取自真实 dashboard 响应，订单数覆盖本用例造单', async ({ page }) => {
    await loginCustomer(page);
    const respPromise = page.waitForResponse(
      res => res.url().includes('/customer-portal/dashboard'),
      { timeout: 30_000 }
    );
    await page.goto(`${BASE_URL}/portal`);
    const body = (await (await respPromise).json()) as {
      data: { order_count: number; in_transit_count: number; receivable_balance: string };
    };
    expect(typeof body.data.order_count, 'order_count 应为数字').toBe('number');
    expect(
      body.data.order_count,
      `概览订单数应至少包含本用例造的 1 张单（实际 ${body.data.order_count}）`
    ).toBeGreaterThanOrEqual(1);
    // 后端口径：在途数不得超过订单总数（partial_shipped + shipped 是子集）。
    expect(body.data.in_transit_count).toBeLessThanOrEqual(body.data.order_count);
    // 应收余额是 Decimal 出参的十进制字符串，不得被前端 Number 化成 NaN。
    expect(body.data.receivable_balance, 'receivable_balance 应为字符串形态').not.toBeNull();

    const cards = page.locator('.dashboard-card');
    await expect(cards, '概览应渲染三张卡').toHaveCount(3);
    await expect(
      cards.nth(0).locator('.dashboard-card__value'),
      '订单总数卡应显示后端返回值'
    ).toHaveText(String(body.data.order_count));
  });

  test('订单列表真实渲染本用例单据，金额列是后端十进制字符串的格式化', async ({ page }) => {
    await loginCustomer(page);
    const respPromise = page.waitForResponse(res => res.url().includes('/customer-portal/orders'), {
      timeout: 30_000,
    });
    await page.goto(`${BASE_URL}/portal/orders`);
    const body = (await (await respPromise).json()) as {
      data: { items: Row[]; total: number; page: number; page_size: number };
    };
    expect(Array.isArray(body.data.items), 'orders 应返回分页信封 items').toBe(true);

    const hit = body.data.items.find(item => String(item.order_no) === orderNo);
    expect(hit, `门户订单列表应包含本用例造的 ${orderNo}`).toBeTruthy();
    // 归属硬门：门户列表里不允许出现任何他户行。
    for (const item of body.data.items) {
      expect(Number(item.customer_id), `列表混入他户行：${String(item.order_no)}`).toBe(customerId);
    }

    const row = page.locator('.el-table__row', { hasText: orderNo }).first();
    await expect(row, `表格应渲染出 ${orderNo} 这一行`).toBeVisible({ timeout: 30_000 });
    // 后端建单返回的 total_amount 原值应出现在该行金额列（前端只做格式化，不改数值）。
    const integerDigits = orderTotal.split('.')[0] ?? '0';
    await expect(
      row,
      `行内应出现后端金额 ${orderTotal} 的渲染（整数位 ${integerDigits}）`
    ).toContainText(integerDigits);
  });

  test('点单号进详情走 sales-orders/{id}，展示同一条记录', async ({ page }) => {
    await loginCustomer(page);
    await page.goto(`${BASE_URL}/portal/orders`);
    const link = page.locator('.el-table__row', { hasText: orderNo }).first().getByRole('button');
    await expect(link, `应有可点的单号 ${orderNo}`).toBeVisible({ timeout: 30_000 });

    const detailPromise = page.waitForResponse(
      res =>
        new RegExp(`/customer-portal/sales-orders/${orderId}$`).test(new URL(res.url()).pathname),
      { timeout: 30_000 }
    );
    await link.click();
    const detailBody = (await (await detailPromise).json()) as { data: Row };
    expect(String(detailBody.data.order_no), '详情单号应等于被点行').toBe(orderNo);
    expect(Number(detailBody.data.customer_id), '详情归属应是绑定客户').toBe(customerId);

    await expect(page, 'URL 应进入详情路由').toHaveURL(new RegExp(`/portal/orders/${orderId}`));
    const descriptions = page.locator('.el-descriptions');
    await expect(descriptions, '详情应渲染描述列表').toBeVisible({ timeout: 30_000 });
    await expect(descriptions).toContainText(orderNo);
    // 后端该视图不含订单行明细，页面不得凭空造出一张明细表。
    // 描述列表有 16 个 label 单元格，strict mode 禁止多命中，故 .first() 后断言文本。
    await expect(
      page.locator('.el-descriptions__label').filter({ hasText: '要求交期' }).first(),
      '详情应含"要求交期"字段'
    ).toBeVisible();
  });

  test('空数据门户页如实空态，不用假行填充', async ({ page }) => {
    await loginCustomer(page);
    for (const path of ['/portal/returns', '/portal/payments', '/portal/reconciliations']) {
      await page.goto(`${BASE_URL}${path}`);
      const table = page.locator('.el-table');
      await expect(table, `${path} 应渲染表格骨架`).toBeVisible({ timeout: 30_000 });
      // 这些单据不由本用例造，若库里恰有该客户数据则放行；否则必须是空态而非假行。
      const rowCount = await page.locator('.el-table__row').count();
      if (rowCount === 0) {
        await expect(
          page.locator('.el-table__empty-text'),
          `${path} 无数据时应显示空态`
        ).toBeVisible();
      }
    }
  });

  test('员工账号访问 /portal 被守卫按越权引导到 /403', async ({ page }) => {
    // 切回员工身份：门户准入按 role_name 判定，admin 不属于 customer。
    await loginViaUI(page, undefined, undefined, true);
    await page.goto(`${BASE_URL}/portal`);
    await expect(page, '员工账号不应进入门户').toHaveURL(/\/403/);
    await expect(page.locator('.portal-nav'), '越权拦截后不得渲染门户导航').toHaveCount(0);
  });

  test.afterAll(async ({ browser }) => {
    const context = await browser.newContext();
    try {
      const page = await context.newPage();
      await loginViaUI(page, undefined, undefined, true);
      for (const id of orderIds) await apiCallRaw(page, 'DELETE', `/sales/orders/${id}`);
      for (const id of userIds) await apiCallRaw(page, 'DELETE', `/users/${id}`);
      for (const id of customerIds) await apiCallRaw(page, 'DELETE', `/crm/customers/${id}`);
    } finally {
      await context.close();
    }
  });
});
