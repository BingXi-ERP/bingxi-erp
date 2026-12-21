/**
 * 关键页面视觉回归：用截图基线替代大量「元素存在」类 E2E 断言。
 *
 * 背景：功能 E2E 只能断言「按钮/表头存在」，改样式错位、文字溢出、配色对比度下降、
 * 布局塌陷时功能断言仍全绿（BUG-016 那类排版问题就靠肉眼发现）。视觉回归逐像素比对，
 * 一处基线顶几十条 UI 断言，且能差异化到「哪块像素变了」。
 *
 * 判据口径：
 * - 只对「结构稳定、数据无关」的页面拍基线：登录页、404、仪表盘骨架、侧栏导航。
 * - 数据区用 mask 遮掉（行内容随种子变），只比骨架/布局/导航/按钮位置。
 * - maxDiffPixelRatio 给较小容差，吸收字体渲染/抗锯齿的亚像素差异。
 * - 基线由 CI 首次 --update-snapshots 生成后提交；之后作为回归守卫，改样式漂移即红。
 */
import { test, expect } from '../diagnose-fixture';
import { BASE_URL } from '../flow/helpers';

const SHOT = { maxDiffPixelRatio: 0.02, animations: 'disabled' as const };

// 视觉回归默认不参与常规 e2e 轮：它依赖已提交的基线图，缺基线会判红。只有显式
// RUN_VISUAL=1 时才启用——🖼️ 视觉回归基线生成 workflow 设该变量跑 --update-snapshots；
// 基线入库后若想升级为常驻回归守卫，把此门去掉即可（届时基线恒在）。
const RUN_VISUAL = process.env.RUN_VISUAL === '1';

/** 容器渲染完成判据：至少一个业务容器挂载，避免拍到白屏/骨架。 */
async function waitMounted(page: import('@playwright/test').Page) {
  await expect(
    page
      .locator(
        '.el-table, .el-table-v2, .el-card, .el-form, .el-tabs, .dashboard-container, .el-result'
      )
      .first()
  ).toBeAttached({ timeout: 30_000 });
}

/** 稳定化：关动画、等字体加载，减少非确定性像素差异。 */
async function stabilize(page: import('@playwright/test').Page) {
  await page.addStyleTag({
    content: `*,*::before,*::after{animation:none !important;transition:none !important;caret-color:transparent !important;}`,
  });
  await page.evaluate(() => (document as Document).fonts?.ready);
}

test.describe('视觉回归基线', () => {
  // 仅 RUN_VISUAL=1 时启用：基线由 🖼️ 视觉回归基线生成 workflow（设该变量）产出并提交。
  test.skip(!RUN_VISUAL, '视觉回归仅 RUN_VISUAL=1 时启用（基线由视觉基线生成 workflow 产出）');

  test('登录页骨架', async ({ page }) => {
    await page.goto(`${BASE_URL}/login`, { waitUntil: 'domcontentloaded' });
    await expect(page.locator('form, .login-container, .el-form').first()).toBeAttached({
      timeout: 30_000,
    });
    await stabilize(page);
    await expect(page).toHaveScreenshot('login-page.png', SHOT);
  });

  test('404 页骨架', async ({ page }) => {
    await page.goto(`${BASE_URL}/__not_found_visual__`, { waitUntil: 'domcontentloaded' });
    await stabilize(page);
    await expect(page).toHaveScreenshot('not-found-page.png', SHOT);
  });

  test('仪表盘骨架', async ({ page }) => {
    await page.goto(`${BASE_URL}/dashboard`, { waitUntil: 'domcontentloaded' });
    await waitMounted(page);
    await stabilize(page);
    await expect(page).toHaveScreenshot('dashboard-skeleton.png', {
      ...SHOT,
      mask: [page.locator('.echarts, canvas, .dashboard-statistics')],
    });
  });

  test('侧栏一级导航结构', async ({ page }) => {
    await page.goto(`${BASE_URL}/dashboard`, { waitUntil: 'domcontentloaded' });
    await waitMounted(page);
    await stabilize(page);
    await expect(page.locator('.aside').first()).toHaveScreenshot('sidebar-rail.png', SHOT);
  });
});
