import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层交互补测（表格行 / 表单入口）。
 *
 * 门禁 e2e-coverage-ratchet 的第五维按 tab 登记「表格行 / 表单提交 / 弹窗」断言缺口；
 * 本文件覆盖其中「表格行 / 表单入口」维度：逐 tab 进入页面，断言列表区渲染出表头行或
 * 空态占位（空库时 el-table 可能被 el-empty 替换），并断言该页存在表单入口按钮。
 * 弹窗维度单独放在 46-element-dialog-gaps.spec.ts，避免文件级命中造成跨 tab 假绿。
 */
const CASES = [
  { name: '高级设置', path: '/advanced' },
  { name: 'AI 扩展概览', path: '/ai-extend' },
  { name: '流程审批', path: '/bpm?workspace_tab=approval' },
  { name: '色卡列表', path: '/color-cards/list' },
  { name: '销售价格', path: '/color-cards/list?workspace_tab=sales-price' },
  { name: '客户池', path: '/customer?workspace_tab=pool' },
  { name: '流转卡', path: '/dye-batch?workspace_tab=flow-cards' },
  { name: '打样管理', path: '/dye-batch?workspace_tab=lab-dip' },
  { name: '固定资产', path: '/fixed-assets' },
  { name: '预算管理', path: '/fixed-assets?workspace_tab=budget' },
  { name: '成本归集', path: '/fixed-assets?workspace_tab=cost' },
  { name: '币种管理', path: '/fixed-assets?workspace_tab=currency' },
  { name: '资金管理', path: '/fixed-assets?workspace_tab=fund' },
  { name: '物流管理', path: '/logistics' },
  { name: 'API 网关', path: '/notification?workspace_tab=api-gateway' },
  { name: '邮件管理', path: '/notification' },
  { name: '数据导入', path: '/notification?workspace_tab=import' },
  { name: '产能分析', path: '/production?workspace_tab=capacity' },
  { name: '排产甘特', path: '/production?workspace_tab=gantt' },
  { name: '排产管理', path: '/production?workspace_tab=scheduling' },
  { name: '销售分析', path: '/sales-analysis' },
  { name: '故障转移', path: '/system-update' },
  { name: '安全管理', path: '/users?workspace_tab=security' },
  { name: '工资单', path: '/wage' },
] as const;

test.describe('元素层交互补测：表格行与表单入口', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 列表与表单入口渲染`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      // 空库时 el-table 可能被 el-empty 替换，表头行与空态任一可见即证明列表区真实渲染
      await expect(
        page.locator('.el-table__row, .el-table__header, .el-empty').first(),
        `${c.path} 应渲染表格行/表头或空态`
      ).toBeVisible({ timeout: 30_000 });

      const actions = page.getByRole('button', {
        name: /新建|新增|创建|保存|提交|确定|自动排程|刷新/,
      });
      expect(await actions.count(), `${c.path} 应渲染表单入口按钮`).toBeGreaterThan(0);
    });
  }
});
