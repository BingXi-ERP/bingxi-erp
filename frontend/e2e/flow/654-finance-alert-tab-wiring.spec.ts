// 654 财务预警 Tab 接线回归：/finance 页内新增的「财务预警」业务 tab 必须真实调用后端列表端点，
// 并把后端词表原值渲染成文案、把状态机门槛体现在行内按钮上。
//
// 背景：finance_alert 的 5 个端点此前后端已注册、前端零调用（体检台账 A 类半成品），
// 本支补上 frontend/src/views/finance/tabs/FinanceAlertTab.vue 与 finance/index.vue 的 tab 挂载。
// 真正被本用例锁住的行为：
//   1) 切到该 tab 会发出真实 GET /finance-alerts，响应是标准分页信封 {items,total,page,page_size}；
//   2) 桌面表格渲染行数恒等于 items 长度（禁止前端造行/兜底掩盖缺键）；
//   3) 筛选下拉与列头使用后端写入方词表：status 为 active/acknowledged/resolved/expired
//      （不是编造的 pending），alert_type 为四类原值（services/finance_alert_service.rs 的 AlertType）；
//   4) 行内按钮门槛与状态机一致：确认只在 active 行出现，解决只在 acknowledged 行出现
//      （finance_alert_service.rs 的 acknowledge/resolve 校验）；
//   5) 选定类型筛选后，请求真的带上 alert_type=<后端原值>，而不是只做前端过滤；
//   6) 点击预警单号会按 ID 发真实 GET /finance-alerts/{id} 并在抽屉里读回同一条记录
//      （详情不是把列表行原样塞进抽屉，也不是伪造字段）。
//
// 断言全部基于真实响应与真实 DOM，无 mock、无 route 拦截、无 test.skip、无放宽。
// 诚实口径：库里没有对应状态的预警时，只断「该类按钮不出现」，不虚构一行来凑断言。
import { test, expect, type Page } from '../diagnose-fixture';
import { BASE_URL, loginViaUI } from './helpers';
import { activeWorkspacePane } from './ui-helpers';

/** 后端分页信封（handlers/finance_alert_handler.rs 的 PagedResponse 序列化形状） */
interface AlertEnvelope {
  items: Array<Record<string, unknown>>;
  total: number;
  page: number;
  page_size: number;
}

const DESKTOP = { width: 1440, height: 900 };

// 与后端写入方逐字一致的词表（顺序即 utils/finance-alert-status.ts 的声明顺序）。
const STATUS_TOKENS = ['active', 'acknowledged', 'resolved', 'expired'];
const TYPE_TOKENS = ['ar_overdue', 'inventory_backlog', 'cash_flow_shortage', 'budget_overrun'];
// 对应的 zh-CN 文案（locales 的 finance.alertStatus.* / finance.alertType.*）。
const STATUS_LABELS = ['待处理', '已确认', '已解决', '已失效'];
const TYPE_LABELS = ['应收逾期', '库存积压', '现金流不足', '预算超支'];

/** 打开第 index 个筛选下拉，返回其可见选项文案（含首项「全部」） */
async function openFilterOptions(page: Page, index: number): Promise<string[]> {
  const selects = activeWorkspacePane(page).locator('.filter-card .el-select');
  await selects.nth(index).click();
  const options = page.locator('.el-select-dropdown__item:visible');
  await expect(options.first(), '筛选下拉应展开出选项').toBeVisible({ timeout: 10_000 });
  const texts = (await options.allInnerTexts()).map(text => text.trim());
  await page.keyboard.press('Escape');
  return texts;
}

test.describe('财务预警 Tab 接线（真实 UI + 真实列表响应）', () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize(DESKTOP);
    await loginViaUI(page);
  });

  test('/finance 出现「财务预警」tab，切过去真实拉取列表且表格行数等于 items 长度', async ({
    page,
  }) => {
    await page.goto(`${BASE_URL}/finance`);
    const pane = activeWorkspacePane(page);
    const businessTabs = pane.locator('.el-tabs__item:visible');
    await expect(businessTabs.first()).toBeVisible({ timeout: 30_000 });
    // 科目管理 / 凭证管理 / 财务预警 三个业务 tab
    await expect(businessTabs, '财务预警 tab 挂载后业务面板应有 3 个 tab').toHaveCount(3);
    const alertTab = pane.getByRole('tab', { name: /^财务预警$/ });
    await expect(alertTab, '应存在名为「财务预警」的业务 tab').toHaveCount(1);

    // 监听注册在点击之前：tab 挂载时 onMounted 立即发列表请求。
    const responsePromise = page.waitForResponse(
      res => res.url().includes('/finance-alerts') && res.request().method() === 'GET',
      { timeout: 30_000 }
    );
    await alertTab.click();
    const resp = await responsePromise;
    expect(resp.ok(), `GET /finance-alerts 应 200：HTTP ${resp.status()}`).toBe(true);

    const body = (await resp.json()) as { data: AlertEnvelope };
    const env = body.data;
    expect(env, '响应 data 应为分页信封对象').toBeTruthy();
    expect(Array.isArray(env.items), `data.items 应为数组：${JSON.stringify(env)}`).toBe(true);
    expect(typeof env.total, 'data.total 应为 number').toBe('number');
    expect(env.page, '请求第 1 页，data.page 应为 1').toBe(1);
    expect(typeof env.page_size, 'data.page_size 应为 number').toBe('number');

    // 列头锁：接线后新增的三列（关联模块/阈值/实际值）必须真实渲染，而不是只写在语言包里。
    const headerText = (
      await pane.locator('.alert-tab .el-table__header').first().innerText()
    ).replace(/\s+/g, '');
    for (const label of [
      '预警单号',
      '预警类型',
      '预警级别',
      '关联模块',
      '阈值',
      '实际值',
      '状态',
    ]) {
      expect(headerText, `桌面表格应渲染「${label}」列头`).toContain(label);
    }

    // 行数一致性：渲染行 === 后端 items 长度（空表则 0 行 + 空态，绝不虚排行）。
    const rows = pane.locator('.alert-tab .el-table__body-wrapper tbody tr.el-table__row');
    if (env.items.length === 0) {
      await expect(rows, '后端空表时前端不得渲染假行').toHaveCount(0);
      await expect(
        pane.locator('.alert-tab .el-table__empty-text'),
        '后端空表应显示表格自带空态文案'
      ).toBeVisible();
    } else {
      await expect(rows, `渲染行数应等于 items 长度(${env.items.length})`).toHaveCount(
        env.items.length
      );
      // 抽首个元素验契约键存在（后端 AlertInfo 出参键名，snake_case）。
      const first = env.items[0];
      for (const key of [
        'id',
        'alert_no',
        'alert_type',
        'alert_level',
        'status',
        'triggered_at',
        'target_module',
        'threshold_value',
        'actual_value',
      ]) {
        expect(first, `AlertInfo 应含 ${key} 键`).toHaveProperty(key);
      }
      // 首行的 alert_no 必须出现在表格里，证明确实渲染的是后端那一条。
      const firstNo = String(first.alert_no);
      await expect(rows.first(), `首行应展示后端返回的 alert_no=${firstNo}`).toContainText(firstNo);
    }
  });

  test('筛选下拉用后端词表原值渲染文案：status 含 expired 且无编造 pending', async ({ page }) => {
    await page.goto(`${BASE_URL}/finance`);
    const pane = activeWorkspacePane(page);
    await expect(pane.locator('.el-tabs__item:visible').first()).toBeVisible({ timeout: 30_000 });
    await pane.getByRole('tab', { name: /^财务预警$/ }).click();
    await expect(pane.locator('.filter-card .el-select').first()).toBeVisible({
      timeout: 30_000,
    });

    // 第 0 个是预警类型，第 2 个是状态（顺序同组件模板）。
    const typeOptions = await openFilterOptions(page, 0);
    expect(typeOptions, '预警类型筛选应为「全部 + 四类原值文案」').toEqual([
      '全部',
      ...TYPE_LABELS,
    ]);

    const statusOptions = await openFilterOptions(page, 2);
    expect(statusOptions, '状态筛选应为「全部 + 四态文案」（active→待处理、含 expired）').toEqual([
      '全部',
      ...STATUS_LABELS,
    ]);
    expect(
      statusOptions.some(label => label === '进行中'),
      '状态词表不存在「进行中」，不得出现该兜底文案'
    ).toBe(false);
  });

  test('选定预警类型筛选后请求真的带 alert_type=<后端原值>', async ({ page }) => {
    await page.goto(`${BASE_URL}/finance`);
    const pane = activeWorkspacePane(page);
    await expect(pane.locator('.el-tabs__item:visible').first()).toBeVisible({ timeout: 30_000 });
    await pane.getByRole('tab', { name: /^财务预警$/ }).click();
    const typeSelect = pane.locator('.filter-card .el-select').first();
    await expect(typeSelect).toBeVisible({ timeout: 30_000 });

    // el-select 的 @change 触发 fetchAlerts；点开后选第一项非「全部」。
    await typeSelect.click();
    const target = page
      .locator('.el-select-dropdown__item:visible')
      .filter({ hasText: TYPE_LABELS[0] })
      .first();
    await expect(target).toBeVisible({ timeout: 10_000 });

    const requestPromise = page.waitForRequest(
      req => req.url().includes('/finance-alerts') && req.method() === 'GET',
      { timeout: 30_000 }
    );
    await target.click();
    const req = await requestPromise;
    const url = new URL(req.url());
    expect(
      url.searchParams.get('alert_type'),
      `筛选应把后端原值发出去（预期 ${TYPE_TOKENS[0]}）：实际 ${url.searchParams.get('alert_type')}`
    ).toBe(TYPE_TOKENS[0]);
    // 词表外的值会让后端 400，这里顺带锁「发送的是合法枚举而非译文」。
    expect(TYPE_TOKENS, '发出的 alert_type 必须落在后端枚举内').toContain(
      String(url.searchParams.get('alert_type'))
    );
  });

  test('点击预警单号打开详情抽屉，详情按 ID 真实读回且与列表行同契约', async ({ page }) => {
    await page.goto(`${BASE_URL}/finance`);
    const pane = activeWorkspacePane(page);
    await expect(pane.locator('.el-tabs__item:visible').first()).toBeVisible({ timeout: 30_000 });
    const listPromise = page.waitForResponse(
      res => res.url().includes('/finance-alerts') && res.request().method() === 'GET',
      { timeout: 30_000 }
    );
    await pane.getByRole('tab', { name: /^财务预警$/ }).click();
    const listEnv = ((await (await listPromise).json()) as { data: AlertEnvelope }).data;
    const rowLoc = pane.locator('.alert-tab .el-table__body-wrapper tbody tr.el-table__row');

    if (listEnv.items.length === 0) {
      // 诚实口径：无数据就没有可点的单号，只锁「前端不得虚排行」，不伪造一条来凑断言。
      await expect(rowLoc, '后端空表时不得渲染假行，因而无单号可点').toHaveCount(0);
      return;
    }

    const first = listEnv.items[0];
    const alertNo = String(first.alert_no);
    const detailPromise = page.waitForResponse(
      res => {
        const path = new URL(res.url()).pathname;
        return (
          /^\/api\/v1\/erp\/finance-alerts\/\d+$/.test(path) && res.request().method() === 'GET'
        );
      },
      { timeout: 30_000 }
    );
    await rowLoc.first().getByRole('button', { name: alertNo }).click();
    const detailResp = await detailPromise;
    expect(detailResp.ok(), `GET /finance-alerts/{id} 应 200：HTTP ${detailResp.status()}`).toBe(
      true
    );
    const detail = ((await detailResp.json()) as { data: Record<string, unknown> }).data;

    // 读回一致性：详情与列表行必须是同一条记录（同 id / 同 alert_no / 同 status）。
    expect(detail.id, '详情 id 应等于被点行的 id').toBe(first.id);
    expect(String(detail.alert_no), '详情 alert_no 应等于被点行的 alert_no').toBe(alertNo);
    expect(String(detail.status), '详情 status 应等于被点行的 status').toBe(String(first.status));

    // 抽屉只在详情请求成功后渲染，且展示的是后端那一条。
    const drawer = page.locator('.el-drawer:visible');
    await expect(drawer, '应出现详情抽屉').toHaveCount(1);
    await expect(drawer, `抽屉应展示后端返回的 alert_no=${alertNo}`).toContainText(alertNo);
    // 详情专属字段（列表未展示的审计列）必须真实渲染出文案。
    const drawerText = (await drawer.innerText()).replace(/\s+/g, '');
    for (const label of ['处理说明', '创建时间', '关联记录ID']) {
      expect(drawerText, `详情抽屉应渲染「${label}」字段`).toContain(label);
    }
  });

  test('行内按钮门槛与状态机一致：确认只给 active，解决只给 acknowledged', async ({ page }) => {
    await page.goto(`${BASE_URL}/finance`);
    const pane = activeWorkspacePane(page);
    await expect(pane.locator('.el-tabs__item:visible').first()).toBeVisible({ timeout: 30_000 });

    const responsePromise = page.waitForResponse(
      res => res.url().includes('/finance-alerts') && res.request().method() === 'GET',
      { timeout: 30_000 }
    );
    await pane.getByRole('tab', { name: /^财务预警$/ }).click();
    const resp = await responsePromise;
    const env = ((await resp.json()) as { data: AlertEnvelope }).data;

    const rowsOf = (status: string) => env.items.filter(item => String(item.status) === status);

    for (const status of STATUS_TOKENS) {
      const targets = rowsOf(status);
      if (targets.length === 0) continue;
      const alertNo = String(targets[0].alert_no);
      const row = pane.locator('.alert-tab .el-table__body-wrapper tbody tr.el-table__row').filter({
        hasText: alertNo,
      });
      await expect(row, `应找到 status=${status} 的首行 ${alertNo}`).toHaveCount(1);
      const acknowledgeBtn = row.getByRole('button', { name: '确认' });
      const resolveBtn = row.getByRole('button', { name: '解决' });
      // 门槛：active 只能确认；acknowledged 只能解决；resolved/expired 两者都不给。
      await expect(
        acknowledgeBtn,
        `status=${status} 的行「确认」按钮应${status === 'active' ? '出现' : '隐藏'}`
      ).toHaveCount(status === 'active' ? 1 : 0);
      await expect(
        resolveBtn,
        `status=${status} 的行「解决」按钮应${status === 'acknowledged' ? '出现' : '隐藏'}`
      ).toHaveCount(status === 'acknowledged' ? 1 : 0);
    }

    // 词表完整性自检：STATUS_TOKENS/TYPE_TOKENS 必须覆盖响应里真实出现的取值，
    // 否则上面的循环会静默跳过，本断言把这种失配变成显式红。
    for (const item of env.items) {
      expect(STATUS_TOKENS, `响应出现词表外 status：${String(item.status)}`).toContain(
        String(item.status)
      );
      expect(TYPE_TOKENS, `响应出现词表外 alert_type：${String(item.alert_type)}`).toContain(
        String(item.alert_type)
      );
    }
  });
});
