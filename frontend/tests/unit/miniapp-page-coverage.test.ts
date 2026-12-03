import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

// Task 10 静态覆盖锁：逐页审计台账必须覆盖最终声明页、PR #1418 消息通知页与旧小程序 195 页审计集。
const read = (file: string) =>
  readFileSync(resolve(process.cwd(), '..', file), 'utf8').replace(/\r\n/g, '\n');

const normalize = (path: string) => path.replace(/\/+/g, '/').replace(/^\/|\/$/g, '');

const pagesJson = JSON.parse(read('miniapp/src/pages.json'));
const legacyApp = JSON.parse(read('miniprogram/app.json'));
const auditText = read('docs/plans/miniapp-phase4-page-audit.md');
// 只解析「逐页审计」表，不把计数口径表误当逐页行。
const auditSection = auditText.split('## 逐页审计')[1] ?? '';

const declaredPages = pagesJson.pages.map((page: { path: string }) => normalize(page.path));

const notificationSlice = [
  'features/notifications/pages/center/index',
  'features/notifications/pages/list/index',
  'features/notifications/pages/detail/index',
];

const legacyAll = [
  ...(legacyApp.pages || []).map((page: string) => normalize(page)),
  ...(
    (legacyApp.subpackages || legacyApp.subPackages || []) as Array<{
      root: string;
      pages: string[];
    }>
  ).flatMap(sub => (sub.pages || []).map((page: string) => normalize(`${sub.root}/${page}`))),
];

const auditLines = auditSection
  .split('\n')
  .filter(line => line.startsWith('| ') && !line.startsWith('| page_path'))
  .filter(line => !/^\|\s*-{3}/.test(line));
const auditRows = auditLines.map(line => normalize(line.slice(1, line.indexOf('|', 1)).trim()));
const auditRowSet = new Set(auditRows);

function auditLineFor(path: string): string {
  const line = auditSection.split('\n').find(row => row.startsWith(`| ${normalize(path)} |`));
  if (!line) throw new Error(`audit 台账缺少页 ${path}`);
  return line;
}

describe('miniapp 195-page audit coverage', () => {
  it('covers every declared miniapp page', () => {
    for (const path of declaredPages) {
      expect(auditRowSet.has(path), `declared page ${path} must have an audit row`).toBe(true);
    }
  });

  it('covers the PR #1418 notification slice', () => {
    for (const path of notificationSlice) {
      expect(auditRowSet.has(path), `PR #1418 page ${path} must have an audit row`).toBe(true);
    }
  });

  it('covers every legacy audited page from the gap ledger', () => {
    for (const path of legacyAll) {
      expect(auditRowSet.has(path), `legacy page ${path} must have an audit row`).toBe(true);
    }
  });

  it('has no duplicate audit rows and no accepted claim without runtime evidence', () => {
    expect(auditRows.length).toBe(auditRowSet.size);
    for (const line of auditLines) {
      expect(line).toContain('NOT ACCEPTED');
    }
  });

  it('requires source evidence for declared pages that are checked out', () => {
    for (const path of declaredPages) {
      const source = `miniapp/src/${path}.vue`;
      const exists = existsSync(resolve(process.cwd(), '..', source));
      expect(auditLineFor(path)).toContain(exists ? `miniapp/src/${path}.vue` : '源码缺失');
    }
  });
});
