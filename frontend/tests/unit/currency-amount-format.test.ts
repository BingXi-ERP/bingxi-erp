import { describe, expect, it } from 'vitest';
import { formatCurrencyAmount } from '@/utils/money';

describe('formatCurrencyAmount：按币种管理展示金额', () => {
  it('人民币符号与单位名称同步展示', () => {
    expect(formatCurrencyAmount('1130', '¥', '人民币')).toBe('¥1,130.00（人民币）');
  });

  it('美元与欧元按币种主档切换符号与单位名称', () => {
    expect(formatCurrencyAmount('12.5', '$', '美元')).toBe('$12.50（美元）');
    expect(formatCurrencyAmount('0', '€', '欧元')).toBe('€0.00（欧元）');
  });

  it('币种主档缺符号或名称时不伪造占位', () => {
    expect(formatCurrencyAmount('100')).toBe('100.00');
    expect(formatCurrencyAmount('100', '¥')).toBe('¥100.00');
    expect(formatCurrencyAmount('100', null, '人民币')).toBe('100.00（人民币）');
  });

  it('null 金额沿用 formatDecimalSafe 口径，非十进制 fail-closed', () => {
    expect(formatCurrencyAmount(null, '¥', '人民币')).toBe('¥0.00（人民币）');
    expect(() => formatCurrencyAmount('abc', '¥', '人民币')).toThrow();
  });
});
