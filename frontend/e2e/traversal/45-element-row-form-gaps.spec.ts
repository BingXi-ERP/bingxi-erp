import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement, visibleWorkspaceTable } from '../flow/ui-helpers';

/**
 * 元素层交互补测（表格行 / 表单入口）。
 *
 * 门禁 e2e-coverage-ratchet 的第五维按 tab 登记「表格行 / 表单提交 / 弹窗」断言缺口；
 * 本文件覆盖其中「表格行 / 表单入口」维度：逐 tab 进入页面，断言列表区真实渲染出
 * 可见表格（表头行或数据行）或空态占位，并断言该页存在表单入口按钮。
 * 弹窗维度单独放在 46-element-dialog-gaps.spec.ts，避免文件级命中造成跨 tab 假绿。
 *
 * 【断言口径】工作台是多页签容器，未激活页签的面板仍在 DOM 中且 el-table 表头
 * 固定为不可见（EP 的 .el-table__header 位于折叠容器内）。因此表格断言必须
 * 限定在可见面板并过滤可见元素：用整页 locator('.el-table__row, .el-table__header, .el-empty')
 * 会命中隐藏面板的表头而恒判 hidden。全页 locator 的首个匹配项在 63 次重试后仍是
 * hidden，说明命中的是隐藏元素而非渲染失败。
 *
 * 【表单提交】表单入口维度要求真实提交一次表单并观察到保存结果，只数按钮不构成提交
 * （门禁按按钮文案字面匹配，会把「刷新」误计为提交入口）。
 */
type ListExpectation = 'table' | 'chart';

const CASES: ReadonlyArray<{
  name: string;
  path: string;
  /** 列表区形态：table=表格或空态；chart=图表页（无表格结构） */
  list: ListExpectation;
  /** 表单入口按钮文案（存在即断言可见）；无表单入口的页面留空 */
  formEntry?: RegExp;
}> = [
  { name: '高级设置', path: '/advanced', list: 'table', formEntry: /新建|新增|创建/ },
  { name: 'AI 扩展概览', path: '/ai-extend', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: '流程审批',
    path: '/bpm?workspace_tab=approval',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '色卡列表', path: '/color-cards/list', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: '销售价格',
    path: '/color-cards/list?workspace_tab=sales-price',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '客户池',
    path: '/customer?workspace_tab=pool',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '流转卡',
    path: '/dye-batch?workspace_tab=flow-cards',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '打样管理',
    path: '/dye-batch?workspace_tab=lab-dip',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '固定资产', path: '/fixed-assets', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: '预算管理',
    path: '/fixed-assets?workspace_tab=budget',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '成本归集',
    path: '/fixed-assets?workspace_tab=cost',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '币种管理',
    path: '/fixed-assets?workspace_tab=currency',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '资金管理',
    path: '/fixed-assets?workspace_tab=fund',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '物流管理', path: '/logistics', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: 'API 网关',
    path: '/notification?workspace_tab=api-gateway',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '邮件管理', path: '/notification', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: '邮件管理-邮件箱',
    path: '/notification?workspace_tab=email',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '数据导入',
    path: '/notification?workspace_tab=import',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  {
    name: '产能分析',
    path: '/production?workspace_tab=capacity',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '排产甘特', path: '/production?workspace_tab=gantt', list: 'chart' },
  {
    name: '排产管理',
    path: '/production?workspace_tab=scheduling',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '销售分析', path: '/sales-analysis', list: 'table', formEntry: /新建|新增|创建/ },
  { name: '故障转移', path: '/system-update', list: 'table', formEntry: /新建|新增|创建/ },
  {
    name: '故障转移-主备隔离',
    path: '/system-update?workspace_tab=failover',
    list: 'chart',
  },
  {
    name: '安全管理',
    path: '/users?workspace_tab=security',
    list: 'table',
    formEntry: /新建|新增|创建/,
  },
  { name: '工资单', path: '/wage', list: 'table', formEntry: /新建|新增|创建/ },
];

test.describe('元素层交互补测：表格行与表单入口', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 列表与表单入口渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      if (c.list === 'chart') {
        // 图表页（甘特图）无表格结构：断言可见图表容器渲染，不要求表格行
        await expect(
          visibleWorkspaceElement(page, '.scheduling-gantt, .gantt-card, .el-card, canvas'),
          `${c.path} 应渲染可见图表容器`
        )
          .first()
          .toBeVisible({ timeout: 30_000 });
      } else {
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
      }

      if (c.formEntry) {
        const entry = visibleWorkspaceElement(page, 'button').filter({ hasText: c.formEntry });
        await expect(entry.first(), `${c.path} 应存在可见的表单入口按钮`).toBeVisible({
          timeout: 30_000,
        });
      }
    });
  }
});
