import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement, visibleWorkspaceTable } from '../flow/ui-helpers';

/**
 * 元素层交互补测（表格行维度）。
 *
 * 只收「默认页签真实渲染可见表格」的页签：逐 tab 进入页面，断言列表区可见表格
 * 存在，且表头行或数据行（空库时为 el-empty 占位）可见。
 * 其它维度分文件，避免一个文件同时命中多维而跨 tab 假绿：
 *   - 46：弹窗开合；47：表单提交（真实提交+回读）；48：无表格结构页签（图表/卡片/设置面板）。
 *
 * 【断言口径】工作台是多页签容器，未激活页签的面板仍在 DOM 中且 el-table 的
 * 表头位于折叠容器内（元素存在但不可见）。所以必须限定在可见业务面板内过滤
 * visible 元素，不能用整页 locator 的 first()——那会命中隐藏面板的表头而恒判 hidden。
 *
 * 【表单入口】仅对有新建入口的页签断言按钮可见；用户可能只在含税/其他录入面
 * 操作，此断言不构成提交覆盖（formSubmit 维度由 47 号真实提交用例承担）。
 */
const CASES: ReadonlyArray<{
  name: string;
  path: string;
  /** 新建类按钮文案（确认入口可见）；无此入口的页签不填，不硬造断言 */
  formEntry?: RegExp;
}> = [
  { name: 'AI 扩展概览', path: '/ai-extend' },
  { name: '流程审批', path: '/bpm?workspace_tab=approval' },
  { name: '色卡列表', path: '/color-cards/list', formEntry: /新建|新增|创建/ },
  {
    name: '销售价格',
    path: '/color-cards/list?workspace_tab=sales-price',
    formEntry: /新建|新增|创建/,
  },
  { name: '客户池', path: '/customer?workspace_tab=pool' },
  {
    name: '流转卡',
    path: '/dye-batch?workspace_tab=flow-cards',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '打样管理',
    path: '/dye-batch?workspace_tab=lab-dip',
    formEntry: /新建|新增|创建/,
  },
  { name: '固定资产', path: '/fixed-assets', formEntry: /新建|新增|创建/ },
  {
    name: '预算管理',
    path: '/fixed-assets?workspace_tab=budget',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '成本归集',
    path: '/fixed-assets?workspace_tab=cost',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '币种管理',
    path: '/fixed-assets?workspace_tab=currency',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '资金管理',
    path: '/fixed-assets?workspace_tab=fund',
    formEntry: /新建|新增|创建/,
  },
  { name: '物流管理', path: '/logistics', formEntry: /新建|新增|创建/ },
  {
    name: 'API 网关',
    path: '/notification?workspace_tab=api-gateway',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '邮件管理-邮件箱',
    path: '/notification?workspace_tab=email',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '数据导入',
    path: '/notification?workspace_tab=import',
    formEntry: /新建|新增|创建/,
  },
  { name: '产能分析', path: '/production?workspace_tab=capacity' },
  { name: '排产管理', path: '/production?workspace_tab=scheduling' },
  { name: '故障转移', path: '/system-update', formEntry: /新建|新增|创建/ },
  { name: '安全管理', path: '/users?workspace_tab=security' },
  { name: '工资单', path: '/wage', formEntry: /新建|新增|创建/ },
];

test.describe('元素层交互补测：表格行', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 列表渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      // 表格页：可见表格存在，且表头行或数据行至少有一个可见（空库时为 el-empty 占位）
      await expect(visibleWorkspaceTable(page).first(), `${c.path} 应渲染可见表格`).toBeVisible({
        timeout: 30_000,
      });
      const rows = visibleWorkspaceElement(
        page,
        '.el-table__row, .el-table__header, .el-empty, [role="row"]'
      );
      await expect(rows.first(), `${c.path} 应渲染表格行/表头或空态`).toBeVisible({
        timeout: 30_000,
      });

      if (c.formEntry) {
        const entry = visibleWorkspaceElement(page, 'button').filter({ hasText: c.formEntry });
        await expect(entry.first(), `${c.path} 应存在可见的表单入口按钮`).toBeVisible({
          timeout: 30_000,
        });
      }
    });
  }
});
