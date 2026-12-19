import { describe, expect, it } from 'vitest';
import { formatAmount } from '@/views/sales/composables/olvFmts';
import { formatCurrency } from '@/views/sales-analysis/composables/saFmts';

describe('销售金额展示走字符串域 Decimal 格式化', () => {
  it('销售订单列表金额：Decimal 字符串补千分位并固定两位，不再裸透传', () => {
    expect(formatAmount('1000.0000')).toBe('¥1,000.00');
    expect(formatAmount('1000.00')).toBe('¥1,000.00');
    expect(formatAmount('0')).toBe('¥0.00');
    expect(formatAmount(null)).toBe('¥0.00');
  });

  it('销售分析金额：Decimal 字符串补千分位并固定两位，不再保留四位小数', () => {
    expect(formatCurrency('1000.0000')).toBe('¥1,000.00');
    expect(formatCurrency('1000.00')).toBe('¥1,000.00');
    expect(formatCurrency(1000)).toBe('¥1,000.00');
  });
});
