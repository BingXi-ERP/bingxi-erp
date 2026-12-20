import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';
import { visibleWorkspaceElement } from '../flow/ui-helpers';

/**
 * 元素层交互补测（无表格结构页签）。
 *
 * 这 5 个页签的默认页渲染的是图表、卡片列表或设置面板，DOM 中不存在可见的
 * el-table——不能硬套表格行断言（45 号只收有表格的页签）。此处改用各页真实的
 * 可见内容容器断言页面确实渲染，并让 tableRow 维度在基线中按判据边界登记。
 *
 * 【约束】本文件不得出现表格行/弹窗/提交类选择器文本，否则门禁会把这些页签
 * 误记为其它维度已覆盖（跨维度假绿）。
 */
const CASES: ReadonlyArray<{ name: string; path: string; root: string }> = [
  { name: '高级设置', path: '/advanced', root: '.advanced-page' },
  { name: '邮件管理-通知中心', path: '/notification', root: '.notification' },
  { name: '销售分析', path: '/sales-analysis', root: '.sales-analysis-page' },
  { name: '排产甘特', path: '/production?workspace_tab=gantt', root: '.scheduling-gantt' },
  {
    name: '故障转移-主备隔离',
    path: '/system-update?workspace_tab=failover',
    root: '.failover-monitor',
  },
];

test.describe('元素层交互补测：无表格结构页签', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 页面内容渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });
      await expect(
        visibleWorkspaceElement(page, c.root).first(),
        `${c.path} 应渲染可见内容容器 ${c.root}`
      ).toBeVisible({ timeout: 30_000 });
    });
  }
});
