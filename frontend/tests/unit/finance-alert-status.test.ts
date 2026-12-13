import { describe, it, expect } from 'vitest';
import {
  FINANCE_ALERT_STATUSES,
  FINANCE_ALERT_TYPES,
  FINANCE_ALERT_LEVELS,
  normalizeFinanceAlertStatus,
  normalizeFinanceAlertType,
  normalizeFinanceAlertLevel,
  financeAlertStatusLabelKey,
  financeAlertStatusTagType,
  financeAlertTypeLabelKey,
  financeAlertLevelLabelKey,
  financeAlertLevelTagType,
} from '@/utils/finance-alert-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('finance-alert-status 财务预警三套词表纯函数', () => {
  it('三套词表均非空且无重复', () => {
    for (const list of [FINANCE_ALERT_STATUSES, FINANCE_ALERT_TYPES, FINANCE_ALERT_LEVELS]) {
      expect(list.length).toBeGreaterThan(0);
      expect(new Set(list).size).toBe(list.length);
    }
  });

  it('状态 normalize 对全部词表值恒等返回', () => {
    for (const s of FINANCE_ALERT_STATUSES) expect(normalizeFinanceAlertStatus(s)).toBe(s);
  });

  it('类型 normalize 对全部词表值恒等返回', () => {
    for (const t of FINANCE_ALERT_TYPES) expect(normalizeFinanceAlertType(t)).toBe(t);
  });

  it('级别 normalize 对全部词表值恒等返回', () => {
    for (const l of FINANCE_ALERT_LEVELS) expect(normalizeFinanceAlertLevel(l)).toBe(l);
  });

  it('三套 normalize 对 null/undefined/空串均返回 undefined', () => {
    for (const value of [null, undefined, '']) {
      expect(normalizeFinanceAlertStatus(value)).toBeUndefined();
      expect(normalizeFinanceAlertType(value)).toBeUndefined();
      expect(normalizeFinanceAlertLevel(value)).toBeUndefined();
    }
  });

  it('三套 normalize 对未知 token 均抛错（不静默兜底）', () => {
    expect(() => normalizeFinanceAlertStatus('__bogus__')).toThrow();
    expect(() => normalizeFinanceAlertType('__bogus__')).toThrow();
    expect(() => normalizeFinanceAlertLevel('__bogus__')).toThrow();
  });

  it('三套 normalize 拒绝大小写变体', () => {
    expect(() => normalizeFinanceAlertStatus('ACTIVE')).toThrow();
    expect(() => normalizeFinanceAlertType('AR_OVERDUE')).toThrow();
    expect(() => normalizeFinanceAlertLevel('CRITICAL')).toThrow();
  });

  it('状态 labelKey 覆盖全部词表值且落在 finance.alertStatus 命名空间', () => {
    for (const s of FINANCE_ALERT_STATUSES) {
      const key = financeAlertStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('finance.alertStatus.')).toBe(true);
    }
  });

  it('类型 labelKey 覆盖全部词表值且落在 finance.alertType 命名空间', () => {
    for (const t of FINANCE_ALERT_TYPES) {
      const key = financeAlertTypeLabelKey(t);
      expect(typeof key).toBe('string');
      expect(key.startsWith('finance.alertType.')).toBe(true);
    }
  });

  it('级别 labelKey 覆盖全部词表值且非空', () => {
    for (const l of FINANCE_ALERT_LEVELS) {
      const key = financeAlertLevelLabelKey(l);
      expect(typeof key).toBe('string');
      expect(key.startsWith('finance.alert')).toBe(true);
    }
  });

  it('三个 labelKey 对缺失值回落 common.statusUnknown', () => {
    expect(financeAlertStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(financeAlertTypeLabelKey(undefined)).toBe('common.statusUnknown');
    expect(financeAlertLevelLabelKey('')).toBe('common.statusUnknown');
  });

  it('状态 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of FINANCE_ALERT_STATUSES) {
      expect(TAG_TYPES).toContain(financeAlertStatusTagType(s));
    }
  });

  it('级别 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const l of FINANCE_ALERT_LEVELS) {
      expect(TAG_TYPES).toContain(financeAlertLevelTagType(l));
    }
  });

  it('两个 tagType 对缺失值回落 info', () => {
    expect(financeAlertStatusTagType(null)).toBe('info');
    expect(financeAlertLevelTagType(undefined)).toBe('info');
  });
});
