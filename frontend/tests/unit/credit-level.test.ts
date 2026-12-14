import { describe, it, expect } from 'vitest';
import {
  CREDIT_LEVEL_VALUES,
  CREDIT_LEVEL_TAG_TYPE,
  creditLevelTagType,
  isUnratedCreditLevel,
} from '@/constants/credit-level';

describe('credit-level 信用等级纯函数', () => {
  it('词表非空且无重复', () => {
    expect(CREDIT_LEVEL_VALUES.length).toBeGreaterThan(0);
    expect(new Set(CREDIT_LEVEL_VALUES).size).toBe(CREDIT_LEVEL_VALUES.length);
  });

  it('着色表覆盖全部词表值', () => {
    for (const level of CREDIT_LEVEL_VALUES) {
      expect(CREDIT_LEVEL_TAG_TYPE[level]).toBeDefined();
      expect(['success', 'warning', 'danger']).toContain(CREDIT_LEVEL_TAG_TYPE[level]);
    }
  });

  it('词表内等级按档位着色', () => {
    for (const level of CREDIT_LEVEL_VALUES) {
      expect(creditLevelTagType(level)).toBe(CREDIT_LEVEL_TAG_TYPE[level]);
    }
  });

  it('null 视为未评，回落中性 info（不与低等级的 danger 混淆）', () => {
    expect(creditLevelTagType(null)).toBe('info');
  });

  it('词表外取值不抛错，标记为 danger（列上无 CHECK，存量值原样展示）', () => {
    expect(creditLevelTagType('ZZZ')).toBe('danger');
    expect(creditLevelTagType('')).toBe('danger');
  });

  it('isUnratedCreditLevel 只认显式 null', () => {
    expect(isUnratedCreditLevel(null)).toBe(true);
    expect(isUnratedCreditLevel('B')).toBe(false);
    expect(isUnratedCreditLevel('')).toBe(false);
  });
});
