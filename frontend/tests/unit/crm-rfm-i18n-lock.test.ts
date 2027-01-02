/**
 * CRM RFM / 客户分级 i18n 契约锁（防后端 snake_case 键与中文档位 token 直渲到界面）。
 * 功能：
 * 1) crm/enhanced/index.vue 的 total_customers 只作为数值绑定，标签走
 *    `t('crmEnhanced.page.totalCustomers')`；
 * 2) zh-CN / en-US 对称定义 crmEnhanced.page.totalCustomers 与
 *    crmRfm.distribution.*（含 totalCustomers → 客户总数 / Total Customers）；
 * 3) 所有 CRM 视图模板不得把 total_customers 等 snake_case token 作为可见标签文本，
 *    RfmTab 分布卡与档位列统一经 token → i18n 键映射渲染。
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 fs 读取仓库内源码文本，不挂载组件、不发网络请求。
 * 传给谁：纯断言，无下游；存什么/存哪里：不落盘、不存储。
 */
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND_ROOT = path.resolve(HERE, '../..');
const CRM_VIEWS = path.join(FRONTEND_ROOT, 'src/views/crm');

const readRepoSource = (absPath: string): string =>
  readFileSync(absPath, 'utf8').replace(/\r\n/g, '\n');

/** 截取 .vue 的顶层 <template>…</template> 正文 */
function templateOf(src: string): string {
  const start = src.indexOf('<template>');
  const end = src.lastIndexOf('</template>');
  if (start < 0 || end <= start) throw new Error('源码缺少 <template> 块，锁需同步修订');
  return src.slice(start + '<template>'.length, end);
}

/** 按顶层键名截取 locale 对象正文（花括号配对） */
function localeSection(src: string, section: string): string {
  const header = new RegExp(`^  ${section}: \\{`, 'm');
  const match = header.exec(src);
  if (!match) throw new Error(`locale 缺少顶层块 ${section}，锁需同步修订`);
  const open = src.indexOf('{', match.index);
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++;
    else if (src[i] === '}') {
      depth--;
      if (depth === 0) return src.slice(open, i + 1);
    }
  }
  throw new Error(`locale 块 ${section} 未闭合`);
}

/** 递归收集 CRM 视图下所有 .vue 的模板文本 */
function collectCrmTemplates(dir: string): Array<{ rel: string; tpl: string }> {
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const abs = path.join(dir, entry.name);
    if (entry.isDirectory()) return collectCrmTemplates(abs);
    if (!entry.name.endsWith('.vue')) return [];
    return [
      {
        rel: path.relative(FRONTEND_ROOT, abs).replace(/\\/g, '/'),
        tpl: templateOf(readRepoSource(abs)),
      },
    ];
  });
}

const ENHANCED_SRC = readRepoSource(path.join(CRM_VIEWS, 'enhanced/index.vue'));
const RFM_SRC = readRepoSource(path.join(CRM_VIEWS, 'tabs/RfmTab.vue'));
const RFM_TPL = templateOf(RFM_SRC);
const ZH = readRepoSource(path.join(FRONTEND_ROOT, 'src/locales/zh-CN.ts'));
const EN = readRepoSource(path.join(FRONTEND_ROOT, 'src/locales/en-US.ts'));
const CRM_TEMPLATES = collectCrmTemplates(CRM_VIEWS);

/** 后端 RfmDistributionCounts / RfmSegment::as_str 的分布键，直渲即国际化缺陷 */
const BACKEND_RFM_DISTRIBUTION_KEYS = ['VIP', '重要', '一般', '低价值', 'total_customers'];

/** 裸 snake_case 标签文本判据：插值或 label/title/placeholder 属性直接承载后端键名 */
const RAW_SNAKE_INTERPOLATION = /\{\{\s*[a-z]+(?:_[a-z0-9]+)+\s*\}\}/;
const RAW_SNAKE_ATTR = /(?:label|title|placeholder)="[a-z]+(?:_[a-z0-9]+)+"/;

describe('CRM RFM 客户分级 i18n 契约锁', () => {
  it('enhanced/index.vue 的 total_customers 仅作数值绑定，标签走 crmEnhanced.page.totalCustomers', () => {
    const tpl = templateOf(ENHANCED_SRC);
    expect(tpl).toMatch(
      /<el-descriptions-item :label="t\('crmEnhanced\.page\.totalCustomers'\)">\s*\{\{\s*leadFunnelReport\.total_customers\s*\}\}\s*<\/el-descriptions-item>/
    );
    expect(tpl).not.toMatch(RAW_SNAKE_INTERPOLATION);
    expect(tpl).not.toMatch(RAW_SNAKE_ATTR);
  });

  it('中英双语对称定义 totalCustomers 文案', () => {
    const zhEnhanced = localeSection(ZH, 'crmEnhanced');
    const enEnhanced = localeSection(EN, 'crmEnhanced');
    expect(zhEnhanced).toMatch(/totalCustomers:\s*'客户总数'/);
    expect(enEnhanced).toMatch(/totalCustomers:\s*'Total Customers'/);

    const distBlock = /distribution:\s*\{([\s\S]*?)\n {4}\}/;
    const zhRfmDist = distBlock.exec(localeSection(ZH, 'crmRfm'));
    const enRfmDist = distBlock.exec(localeSection(EN, 'crmRfm'));
    expect(zhRfmDist, 'zh-CN 缺少 crmRfm.distribution 块').not.toBeNull();
    expect(enRfmDist, 'en-US 缺少 crmRfm.distribution 块').not.toBeNull();

    const zhEntries = Object.fromEntries(
      [...zhRfmDist![1].matchAll(/^\s{6}(\w+):\s*'([^']*)'/gm)].map(m => [m[1], m[2]])
    );
    const enEntries = Object.fromEntries(
      [...enRfmDist![1].matchAll(/^\s{6}(\w+):\s*'([^']*)'/gm)].map(m => [m[1], m[2]])
    );
    expect(Object.keys(zhEntries).sort()).toEqual(Object.keys(enEntries).sort());
    expect(zhEntries).toEqual({
      vip: 'VIP',
      important: '重要',
      normal: '一般',
      lowValue: '低价值',
      totalCustomers: '客户总数',
    });
    expect(enEntries).toEqual({
      vip: 'VIP',
      important: 'Important',
      normal: 'General',
      lowValue: 'Low Value',
      totalCustomers: 'Total Customers',
    });
  });

  it('RfmTab 分布卡与档位列均走 token → i18n 映射，不直渲后端键', () => {
    expect(CRM_TEMPLATES.length).toBeGreaterThanOrEqual(10);
    for (const key of BACKEND_RFM_DISTRIBUTION_KEYS) {
      expect(RFM_SRC, `RFM 映射表缺少后端键 ${key}`).toContain(`${key}: 'crmRfm.distribution.`);
    }
    expect(RFM_TPL).toContain('{{ distributionLabel(level) }}');
    expect(RFM_TPL).not.toContain('>{{ level }}');
    for (const key of BACKEND_RFM_DISTRIBUTION_KEYS) {
      expect(RFM_SRC, `RFM 源码不得把 ${key} 作为可见字面量`).not.toMatch(
        new RegExp(`>\\s*\\{\\{\\s*['"\`]?${key}['"\`]?\\s*\\}\\}`)
      );
    }
  });

  it('CRM 全量视图模板无裸 snake_case 标签文本', () => {
    for (const { rel, tpl } of CRM_TEMPLATES) {
      expect(tpl, `${rel} 模板存在裸 snake_case 插值`).not.toMatch(RAW_SNAKE_INTERPOLATION);
      expect(tpl, `${rel} 模板存在裸 snake_case 属性标签`).not.toMatch(RAW_SNAKE_ATTR);
    }
    // 检测力自证：复现缺陷夹具必须被上述判据抓到
    expect('{{ total_customers }}').toMatch(RAW_SNAKE_INTERPOLATION);
    expect('<span label="total_customers">').toMatch(RAW_SNAKE_ATTR);
  });
});
