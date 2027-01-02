/**
 * 工作台页签与质量页签空态/失败态契约锁。
 * 功能：pin 住懒加载页签的骨架/失败回退组件与质量三页签的加载失败显式空态——
 * 切页签不再纯白闪烁、chunk 失效不再永久白屏、列表失败不再伪装「暂无数据」。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内前端源码与双语文案，不执行组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const load = (rel: string) =>
  readFileSync(path.join(FRONTEND_ROOT, rel), 'utf8').replace(/\r\n/g, '\n');

const WORKSPACES = load('src/config/workspaces.ts');
const LOADING = load('src/components/WorkspaceTabLoading.vue');
const TAB_ERROR = load('src/components/WorkspaceTabError.vue');
const STANDARD = load('src/views/quality/tabs/StandardTab.vue');
const RECORD = load('src/views/quality/tabs/RecordTab.vue');
const DEFECT = load('src/views/quality/tabs/DefectTab.vue');
const ZH = load('src/locales/zh-CN.ts');
const EN = load('src/locales/en-US.ts');

describe('工作台懒加载页签：骨架与失败回退', () => {
  it('tab() 的 defineAsyncComponent 必须同时配置骨架与失败组件', () => {
    expect(WORKSPACES).toMatch(
      /component: defineAsyncComponent\(\{\s*loader: component,\s*loadingComponent: WorkspaceTabLoading,\s*errorComponent: WorkspaceTabError,\s*\}\)/
    );
  });

  it('骨架组件渲染 el-skeleton，失败组件提供刷新重试入口', () => {
    expect(LOADING).toContain('<el-skeleton');
    expect(TAB_ERROR).toContain("t('workspace.errors.loadFailedTitle')");
    expect(TAB_ERROR).toContain('window.location.reload()');
  });
});

describe('质量三页签：加载失败显式空态可重试', () => {
  it('标准/缺陷页签失败置位 loadError，桌面表格 #empty 呈现失败空态与重试', () => {
    for (const src of [STANDARD, DEFECT]) {
      expect(src).toContain('const loadError = ref(false);');
      expect(src).toContain('loadError.value = true;');
      expect(src).toMatch(/<template #empty>\s*<el-empty v-if="loadError"/);
      expect(src).toMatch(/<el-empty\s+v-if="!loading && \w+\.length === 0"/);
    }
  });

  it('检验记录页签经 useTableApi onError 置位失败态，桌面/移动均给重试入口', () => {
    expect(RECORD).toContain('onError: () => {');
    expect(RECORD).toContain('loadError.value = true;');
    expect(RECORD).toContain('const retryRecords = (): void => {');
    expect(RECORD).toMatch(/<el-empty\s+v-if="!isPhone && loadError"/);
    expect(RECORD).toMatch(/<el-empty\s+v-if="!loading && data\.length === 0"/);
  });

  it('空态/失败/重试词条中英双侧齐全', () => {
    for (const k of [
      "loadFailedTitle: '页签加载失败'",
      "messageEmptyStandards: '暂无质量标准'",
      "messageEmptyRecords: '暂无检验记录'",
      "messageEmptyDefects: '暂无不合格品记录'",
      "messageFetchFailed: '获取检验记录失败'",
    ]) {
      expect(ZH).toContain(k);
    }
    for (const k of [
      "loadFailedTitle: 'Failed to load this tab'",
      "messageEmptyStandards: 'No quality standards yet'",
      "messageEmptyRecords: 'No inspection records yet'",
      "messageEmptyDefects: 'No unqualified records yet'",
      "messageFetchFailed: 'Failed to fetch inspection records'",
    ]) {
      expect(EN).toContain(k);
    }
  });
});
