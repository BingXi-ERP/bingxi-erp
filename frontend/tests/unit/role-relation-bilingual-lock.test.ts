/**
 * 角色关系中英文展示契约锁（tester 8306620379 / 8306314119）。
 * 功能：钉死 ① inherit 关系类型 token 的中英映射；② 15 个内置角色 + 12 个遗留英文角色码
 *       的中英角色标签键对称且全部以完整字面量被源码引用；③ 角色码列优先查双语角色标签
 *       （含总经理 gm 与中文角色名别名），时间列一律走 formatDateTime 不露 ISO 原串。
 * 调用方：vitest（tests/unit，CI vitest job）。入参：仅读仓库源码文本与 formatDateTime，
 *       不执行组件、不发网络请求；传给谁：纯断言，无下游。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';
import { formatDateTime } from '@/utils';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const read = (p: string) =>
  readFileSync(path.join(FRONTEND_ROOT, p), 'utf8').replace(/\r\n/g, '\n');

const view = read('src/views/system-governance/index.vue');
const zh = read('src/locales/zh-CN.ts');
const en = read('src/locales/en-US.ts');

const localeBlock = (src: string, name: string): string => {
  const start = src.indexOf(`  ${name}: {`);
  expect(start, `缺少 ${name} 块`).toBeGreaterThanOrEqual(0);
  return src.slice(start, src.indexOf('\n  },', start));
};

const ROLE_CODES = [
  'admin',
  'operator',
  'gm',
  'sales_manager',
  'sales_rep',
  'customer',
  'purchase',
  'warehouse',
  'production',
  'quality_safety',
  'finance',
  'cashier',
  'logistics',
  'hr',
  'auditor',
  'purchase_manager',
  'purchase_clerk',
  'inventory_manager',
  'warehouse_keeper',
  'qc_manager',
  'quality_inspector',
  'finance_manager',
  'accountant',
  'hr_manager',
  'hr_specialist',
  'crm_manager',
  'crm_rep',
];

describe('角色关系中英文展示契约锁', () => {
  it('inherit 后端 token 在列映射与中英词表中齐全', () => {
    expect(view).toMatch(/inherit:\s*'systemGovernance\.relationTypeToken\.inherit'/);
    expect(localeBlock(zh, 'systemGovernance')).toContain("inherit: '继承'");
    expect(localeBlock(en, 'systemGovernance')).toContain("inherit: 'Inherit'");
  });

  it('内置 15 角色与遗留 12 角色码标签键中英对称且以完整字面量引用', () => {
    const zhGov = localeBlock(zh, 'systemGovernance');
    const enGov = localeBlock(en, 'systemGovernance');
    for (const code of ROLE_CODES) {
      const key = `systemGovernance.roleLabel.${code}`;
      expect(zhGov, `zh-CN 缺少 ${key}`).toMatch(new RegExp(`\\b${code}:\\s*'[^']+'`));
      expect(enGov, `en-US 缺少 ${key}`).toMatch(new RegExp(`\\b${code}:\\s*'[^']+'`));
      expect(view, `源码未以完整字面量引用 ${key}`).toContain(`'${key}'`);
    }
    expect(view).toContain("销售执行: 'systemGovernance.roleLabel.sales_rep'");
    expect(view).toMatch(
      /if \(col\.prop === 'parent_role_code' \|\| col\.prop === 'child_role_code'\) \{[\s\S]*?roleLabel\(String\(raw\)\)/
    );
  });

  it('时间列与详情/决策日志时间均本地格式化，不渲染 ISO 原串', () => {
    expect(view).toContain("import { formatDateTime } from '@/utils';");
    expect(view).toMatch(/if \(col\.date\) return formatDateTime\(String\(raw\)\);/);
    expect(view).toMatch(
      /\{ prop: 'created_at', labelKey: 'systemGovernance\.column\.createdAt', date: true/
    );
    expect(view).toMatch(/DETAIL_DATE_PROPS\.has\(prop\)\) return formatDateTime\(String\(raw\)\)/);
    expect(view).toMatch(/l\.created_at \? formatDateTime\(String\(l\.created_at\)\)/);
    for (const prop of ['approver1_at', 'approver2_at', 'completed_at']) {
      expect(view, `详情时间未格式化 ${prop}`).toMatch(new RegExp(`'${prop}'`));
    }
    const formatted = formatDateTime('2026-12-17T05:05:19.000Z');
    expect(formatted).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/);
    expect(formatted).not.toMatch(/[TZ.]/);
  });
});
