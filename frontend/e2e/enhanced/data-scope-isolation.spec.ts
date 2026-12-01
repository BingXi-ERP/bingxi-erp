// 数据范围行级隔离 E2E — enhanced/data-scope-isolation
// 前置说明：CI 不执行 #[ignore] 的 RLS 集成测试，本 spec 以真实 API 回读证明
//   应用层 data_scope 过滤（self/dept/all）按 user_id 正确限制可见行，
//   非 localStorage mock。
// 核心验证逻辑：
//   1. 两个不同 user_id 且 role.data_scope=self 的用户各自登录
//   2. User A 建线索（owner_id = A 的 user_id）
//   3. User B 列表 GET → 看不到 A 的私有行
//   4. User A 列表 GET → 能看到自己的行
//   5. admin (data_scope=all) 能看到所有行
//   6. 按 ID GET 越权 → 403 permission_denied（IDOR 防护验证）
import { test, expect } from '../diagnose-fixture';
import { applyAuthMocks } from '../smoke/_helpers';
import {
  apiCall,
  apiCallRaw,
  genCode,
  tryCleanup,
  getRoleCredential,
  BASE_URL,
  API_BASE,
  API_PREFIX,
} from '../flow/helpers';

const CLEANUP: Array<{ path: string; label: string }> = [];
test.afterEach(async ({ page }) => {
  for (const c of CLEANUP.reverse()) await tryCleanup(page, 'DELETE', c.path, c.label);
  CLEANUP.length = 0;
});

/**
 * 以指定角色登录并在该上下文中创建一条线索，返回 lead ID。
 * 使用独立 BrowserContext 保证 cookie 隔离。
 */
async function createUserAndSeedLead(
  browser: import('@playwright/test').Browser,
  role: string,
  leadCompanyPrefix: string
): Promise<{
  context: import('@playwright/test').BrowserContext;
  page: import('@playwright/test').Page;
  userId: number;
  leadId: number;
  leadNo: string;
}> {
  const cred = getRoleCredential(role);
  // global-setup ensureRoleUsers 必须保证角色凭证就绪；缺失属 setup 缺陷，判红不 skip 掩盖
  if (!cred) {
    throw new Error(
      `角色 ${role} 凭证不存在——global-setup ensureRoleUsers 未正确执行，属 setup 缺陷判红`
    );
  }

  // storageState 显式置空：browser.newContext 会继承 testInfo.project.use 的
  // storageState（playwright.config.ts:66 = 分片主账号 e2e_admin_s{n} 的 cookie），
  // 不置空则本 context 实际带着 admin 身份，"不同用户隔离"前提被伪造成同一身份。
  // password 必须取 cred.password：角色账号初始密码是 ensureRoleUsers 的
  // DEFAULT_ROLE_PASSWORD，而非分片主账号 TEST_PASSWORD——
  // 只传 username 时 applyAuthMocks 用主账号密码登录， 里整片 401
  // （backend.log rs31:17482 reason="无效的密码: 密码错误"）。
  const context = await browser.newContext({
    baseURL: BASE_URL,
    storageState: { cookies: [], origins: [] },
  });
  await applyAuthMocks(context, { username: cred.username, password: cred.password });
  const page = await context.newPage();

  // 获取该用户 ID
  const me = await apiCallRaw<{ id: number }>(page, 'GET', '/auth/me');

  // 建一条线索
  const leadNo = genCode(leadCompanyPrefix);
  const created = await apiCall<{ id?: number }>(page, 'POST', '/customer?workspace_tab=leads', {
    lead_no: leadNo,
    lead_status: 'new',
    company_name: `隔离测试 ${leadNo}`,
    contact_name: '测试联系人',
    lead_source: 'WEBSITE',
    mobile_phone: '13700137001',
    email: `${leadNo}@test.com`,
    priority: 'LOW',
  });
  if (!created.data?.id) {
    await context.close();
    throw new Error(`建线索失败：${JSON.stringify(created)}`);
  }

  return { context, page, userId: me.id, leadId: created.data.id, leadNo };
}

/**
 * 线索分页出参的列表数组定位：唯一信封 PaginatedResponse{items,total,page,page_size}
 * （backend/src/services/crm/lead.rs 的 list_leads 产出）。取不到 items 数组就点名载荷
 * 判红——兜底成空数组会把契约漂移伪装成"该行不可见"，让隔离与可见断言同时失去检测力。
 */
function leadRows<T extends { id: number }>(payload: { items: T[] }, who: string): T[] {
  expect(
    Array.isArray(payload.items),
    `${who} 的 /crm/leads 出参缺 items 数组键，实际载荷 ${JSON.stringify(payload)}`
  ).toBe(true);
  return payload.items;
}

test.describe('数据范围行级隔离（self scope）', () => {
  test('self-01 不同 self 用户互不可见私有行', async ({ browser }) => {
    // User A: salesperson（data_scope=self，由 ensureRoleUsers 建角色默认 self）
    const userA = await createUserAndSeedLead(browser, 'salesperson', 'E2E-ISO-A');
    // User B: customer_service（data_scope=self，与 A 不同 user_id）
    const userB = await createUserAndSeedLead(browser, 'customer_service', 'E2E-ISO-B');

    try {
      // 两个用户应有不同的 user_id（前提条件）
      expect(
        userA.userId,
        `User A(${userA.userId}) 与 User B(${userB.userId}) 必须为不同用户`
      ).not.toBe(userB.userId);

      // User B 列表：不应看到 User A 的线索
      const listB = await apiCallRaw<{ items: Array<{ id: number; lead_no: string }> }>(
        userB.page,
        'GET',
        '/customer?workspace_tab=leads&page=1&page_size=100'
      );
      const itemsB = leadRows(listB, 'User B');
      const aLeadInBList = itemsB.find(l => l.id === userA.leadId);
      expect(
        aLeadInBList,
        `User B(self scope, id=${userB.userId}) 不应看到 User A(id=${userA.userId}) 的私有线索 ${userA.leadId}`
      ).toBeUndefined();

      // User A 列表：应看到自己的线索
      const listA = await apiCallRaw<{ items: Array<{ id: number; lead_no: string }> }>(
        userA.page,
        'GET',
        '/customer?workspace_tab=leads&page=1&page_size=100'
      );
      const itemsA = leadRows(listA, 'User A');
      const ownLeadInAList = itemsA.find(l => l.id === userA.leadId);
      expect(
        ownLeadInAList,
        `User A(self scope) 应能看到自己创建的线索 ${userA.leadId}`
      ).toBeDefined();
    } finally {
      // 清理
      await tryCleanup(userA.page, 'DELETE', `/crm/leads/${userA.leadId}`, 'crm_lead');
      await tryCleanup(userB.page, 'DELETE', `/crm/leads/${userB.leadId}`, 'crm_lead');
      await userA.context.close();
      await userB.context.close();
    }
  });

  test('self-02 self 用户按 ID GET 越权访问他人线索返回 403', async ({ browser }) => {
    // User A 建线索
    const userA = await createUserAndSeedLead(browser, 'salesperson', 'E2E-IDOR');

    // User B（不同 self 用户）尝试直接按 ID 获取 User A 的线索
    const credB = getRoleCredential('customer_service');
    // global-setup ensureRoleUsers 必须保证角色凭证就绪；缺失属 setup 缺陷，判红不 skip 掩盖
    if (!credB) {
      throw new Error(
        'customer_service 角色凭证不存在——global-setup ensureRoleUsers 未正确执行，属 setup 缺陷判红'
      );
    }
    // 独立空 storageState：不置空则 newContext 继承 use.storageState 的 admin cookie，
    // B 的请求会以 admin(all scope) 身份发出，越权 403 断言将被伪造成 200 假绿
    const contextB = await browser.newContext({
      baseURL: BASE_URL,
      storageState: { cookies: [], origins: [] },
    });
    await applyAuthMocks(contextB, { username: credB.username, password: credB.password });
    const pageB = await contextB.newPage();

    try {
      // User B GET User A 的线索 → 应被 check_resource_owner 拒绝（data_scope=self, A≠B）
      const resp = await pageB.request.fetch(`${API_BASE}${API_PREFIX}/crm/leads/${userA.leadId}`, {
        method: 'GET',
        headers: { 'X-Requested-With': 'XMLHttpRequest' },
      });
      expect(
        resp.status(),
        `User B(self) 按 ID 访问 User A 的私有线索应返回 403（实际 ${resp.status()}）`
      ).toBe(403);
    } finally {
      await tryCleanup(userA.page, 'DELETE', `/crm/leads/${userA.leadId}`, 'crm_lead');
      await userA.context.close();
      await contextB.close();
    }
  });

  // 4.14「搜索与权限叠加」：self scope 用户带 keyword 搜索时，结果集仍受 owner/dept 行级隔离
  // 约束，不能用搜索绕开可见范围。后端 services/crm/lead.rs 的 list_leads 在 :134 应用 keyword
  // 模糊条件、:152 对同一查询串联 apply_department_scope_with_pool，二者同处一条查询链——keyword
  // 只收紧结果集、不绕过隔离。self-01/02 只覆盖无 keyword 的列表与按 ID GET，本用例补关键词维度。
  test('self-05 self 用户带 keyword 搜索仍看不到他人私有行（4.14 搜索×权限叠加）', async ({
    page,
    browser,
  }) => {
    const prefix = 'E2E-SCOPE-KW';
    // 两个不同 user_id 的 self 用户各建一条线索，leadNo 均含唯一前缀：
    // company_name = `隔离测试 ${leadNo}`，keyword=prefix 可同时命中两行。
    const userA = await createUserAndSeedLead(browser, 'salesperson', prefix);
    const userB = await createUserAndSeedLead(browser, 'customer_service', prefix);

    try {
      // 正向对照①：admin(all scope) 带 keyword=prefix 必须同时命中 A、B 两行——证明 keyword
      // 查询机制工作、两行确实在库、前缀可匹配。缺此对照时"B 搜不到 A"可能只是 keyword
      // 断裂或行不存在的假绿。
      const adminList = await apiCallRaw<{ items: Array<{ id: number; lead_no: string }> }>(
        page,
        'GET',
        `/customer?workspace_tab=leads&keyword=${encodeURIComponent(prefix)}&page=1&page_size=50`
      );
      const adminItems = leadRows(adminList, 'admin keyword 正向对照');
      const adminA = adminItems.find(l => l.id === userA.leadId);
      const adminB = adminItems.find(l => l.id === userB.leadId);
      expect(
        adminA && adminB,
        `admin(all scope) 带 keyword=${prefix} 应同时命中 User A(${userA.leadId}) 与 User B(${userB.leadId}) 两行（证明搜索通道与前缀有效）`
      ).toBeTruthy();
      expect(
        adminA!.lead_no === userA.leadNo,
        `admin 命中 A 行的 lead_no 应等于建单入参，实际=${JSON.stringify(adminA!.lead_no)}`
      ).toBe(true);

      // 核心负例②：User B(self) 带同一 keyword 搜索，结果必须命中自己的行（证明 B 的搜索
      // 通道有效、不是空会话假绿），同时不得含 A 的私有行——搜索不能绕开 data_scope 隔离。
      const bList = await apiCallRaw<{ items: Array<{ id: number }> }>(
        userB.page,
        'GET',
        `/customer?workspace_tab=leads&keyword=${encodeURIComponent(prefix)}&page=1&page_size=50`
      );
      const itemsB = leadRows(bList, 'User B keyword 隔离');
      expect(
        itemsB.find(l => l.id === userB.leadId),
        `User B(self) 带 keyword=${prefix} 应命中自己建的行 ${userB.leadId}（证明搜索通道有效，负例不是空会话假绿）`
      ).toBeDefined();
      expect(
        itemsB.find(l => l.id === userA.leadId),
        `User B(self) 带 keyword=${prefix} 不应看到 User A 的私有行 ${userA.leadId}——搜索不得绕开 data_scope 隔离`
      ).toBeUndefined();
    } finally {
      await tryCleanup(userA.page, 'DELETE', `/crm/leads/${userA.leadId}`, 'crm_lead');
      await tryCleanup(userB.page, 'DELETE', `/crm/leads/${userB.leadId}`, 'crm_lead');
      await userA.context.close();
      await userB.context.close();
    }
  });

  test('self-03 admin(all scope) 可看到任意 self 用户的私有行', async ({ page, browser }) => {
    // User A (self scope) 建线索
    const userA = await createUserAndSeedLead(browser, 'salesperson', 'E2E-ADMIN-VIEW');

    try {
      // 主测试 page/context 使用默认 e2e_admin（all scope）
      // 直接 GET User A 的线索 → admin 应通过 check_resource_owner（All 始终 true）
      const lead = await apiCallRaw<{ id: number; lead_no: string; owner_id: number }>(
        page,
        'GET',
        `/crm/leads/${userA.leadId}`
      );
      expect(lead.id).toBe(userA.leadId);
      expect(lead.owner_id).toBe(userA.userId);

      // 列表搜索也能看到（keyword 匹配 company_name 含前缀）
      const list = await apiCallRaw<{
        items: Array<{ id: number; lead_no: string; company_name: string }>;
      }>(
        page,
        'GET',
        `/customer?workspace_tab=leads&keyword=${encodeURIComponent('E2E-ADMIN-VIEW')}&page=1&page_size=50`
      );
      const items = leadRows(list, 'admin');
      const found = items.find(l => l.id === userA.leadId);
      expect(found, 'admin(all scope) 列表应包含 User A 的行').toBeDefined();
      // 命中存在之外再钉真实业务列：单号必须与建单入参逐字符相同，company_name 必须真实含
      // 搜索前缀。只断行存在时，行内列串位或返回空壳都能蒙过，隔离取证就失去数值依据。
      expect(
        found!.lead_no,
        `搜索命中行的 lead_no 应等于建单入参单号，实际=${JSON.stringify(found!.lead_no)}`
      ).toBe(userA.leadNo);
      expect(
        typeof found!.company_name === 'string' && found!.company_name.includes('E2E-ADMIN-VIEW'),
        `搜索命中行的 company_name 应真实含 keyword 前缀，实际=${JSON.stringify(
          found!.company_name
        )}`
      ).toBe(true);
    } finally {
      await tryCleanup(userA.page, 'DELETE', `/crm/leads/${userA.leadId}`, 'crm_lead');
      await userA.context.close();
    }
  });

  test('self-04 隔离验证基于真实 DB 而非 localStorage mock（负向：无 cookie 应 401）', async ({
    browser,
  }) => {
    // 创建一个未认证的裸请求，访问线索列表 → 应被 auth 中间件 401 拦截
    // 假绿前兆实证：本行原写法 newContext 不指定 storageState 时，会继承
    // playwright.config.ts:66 的 use.storageState（分片主账号 cookie），"匿名"请求
    // 实际带着 e2e_admin_s31 的 access_token 到达后端（backend.log rs31 22:58:14
    // "从 access_token Cookie 获取Token … 认证成功 user_id=2 username=e2e_admin_s31"）
    // ⇒ 返回 200 而非 401。断言本身正确且必须保持精确 401，修的是"匿名"这个前置。
    const anonymousContext = await browser.newContext({
      baseURL: BASE_URL,
      storageState: { cookies: [], origins: [] },
    });
    const anonPage = await anonymousContext.newPage();

    try {
      const resp = await anonPage.request.fetch(
        `${API_BASE}${API_PREFIX}/customer?workspace_tab=leads&page=1&page_size=1`,
        { method: 'GET', headers: { 'X-Requested-With': 'XMLHttpRequest' } }
      );
      // 无 auth cookie → 401
      expect(
        resp.status(),
        `无认证态访问业务 API 应返回 401（证明隔离依赖真实后端鉴权而非前端 mock）`
      ).toBe(401);
    } finally {
      await anonymousContext.close();
    }
  });
});
