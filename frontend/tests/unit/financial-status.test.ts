import { describe, it, expect } from 'vitest';
import {
  FINANCIAL_STATUSES,
  normalizeFinancialStatus,
  financialStatusLabelKey,
  financialStatusTagType,
} from '@/utils/financial-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('financial-status 财务分析对象状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(FINANCIAL_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(FINANCIAL_STATUSES).size).toBe(FINANCIAL_STATUSES.length);
  });

  it('词表与后端 master_data 模块一致（全小写）', () => {
    for (const s of FINANCIAL_STATUSES) expect(s).toBe(s.toLowerCase());
    expect(FINANCIAL_STATUSES).toContain('active');
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of FINANCIAL_STATUSES) expect(normalizeFinancialStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeFinancialStatus(null)).toBeUndefined();
    expect(normalizeFinancialStatus(undefined)).toBeUndefined();
    expect(normalizeFinancialStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 与历史脏值 executed/failed 抛错', () => {
    expect(() => normalizeFinancialStatus('__bogus__')).toThrow();
    expect(() => normalizeFinancialStatus('executed')).toThrow();
    expect(() => normalizeFinancialStatus('failed')).toThrow();
  });

  it('normalize 拒绝大小写变体', () => {
    expect(() => normalizeFinancialStatus('ACTIVE')).toThrow();
  });

  it('labelKey 覆盖全部词表值并拼出 finance.statusLabels 前缀键', () => {
    for (const s of FINANCIAL_STATUSES) {
      const key = financialStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key).toBe(`finance.statusLabels.${s}`);
    }
  });

  it('labelKey 对缺失值回落 common.statusUnknown', () => {
    expect(financialStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(financialStatusLabelKey(undefined)).toBe('common.statusUnknown');
    expect(financialStatusLabelKey('')).toBe('common.statusUnknown');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of FINANCIAL_STATUSES) expect(TAG_TYPES).toContain(financialStatusTagType(s));
  });

  it('tagType 对缺失值回落 info', () => {
    expect(financialStatusTagType(undefined)).toBe('info');
  });
});
