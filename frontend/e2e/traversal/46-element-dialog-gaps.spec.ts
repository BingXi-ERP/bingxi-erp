import { expect, test } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

/**
 * 元素层交互补测（弹窗维度）。
 *
 * 与 45-element-row-form-gaps.spec.ts 分开，避免一个文件命中多个 tab 时把弹窗断言
 * 跨 tab 误判为已覆盖。这里只覆盖页面自身有明确新建弹窗入口的 tab：
 *   - /advanced：顶层「报表订阅」内置 tab 的「新建订阅」弹窗（primary 入口）
 *   - /dye-batch?workspace_tab=lab-dip：打样管理的「新建打样通知」弹窗
 *   - /wage：工资单的「新建工资单」弹窗
 * 只开合不提交，避免真库写数据；断言 el-dialog 真实渲染并可见，按 Escape 关闭。
 * 色卡归档确认框用例在 49 号文件——它含 API 写操作与表格行定位，
 * 与其放同一文件，不如拆开避免把 tableRow/formSubmit 维度顺带记到这 3 个页签。
 */
const CASES = [
  {
    name: '高级设置-报表订阅',
    path: '/advanced',
    tab: '报表订阅',
    trigger: '新建订阅',
  },
  {
    name: '打样管理',
    path: '/dye-batch?workspace_tab=lab-dip',
    trigger: '新建打样通知',
  },
  {
    name: '工资单',
    path: '/wage',
    trigger: '新建工资单',
  },
] as const;

test.describe('元素层交互补测：弹窗开合', () => {
  for (const c of CASES) {
    test(`${c.name} ${c.path} 弹窗可打开并关闭`, async ({ page }) => {
      await page.goto(`${BASE_URL}${c.path}`, { waitUntil: 'domcontentloaded' });
      await expect(page.locator('body')).toBeVisible({ timeout: 30_000 });

      if ('tab' in c && c.tab) {
        await page.getByRole('tab', { name: c.tab }).click();
      }
      await page.getByRole('button', { name: c.trigger }).click();
      await expect(page.locator('.el-dialog:visible').first()).toBeVisible({ timeout: 30_000 });
      await page.keyboard.press('Escape');
      await expect(page.locator('.el-dialog:visible').first()).toBeHidden({ timeout: 30_000 });
    });
  }
});
