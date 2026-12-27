import { describe, expect, it } from 'vitest';
import { formatWithCurrencyList } from '@/composables/useCurrencyFormat';
import type { Currency } from '@/api/currency';

const list: Currency[] = [
  { id: 1, code: 'CNY', name: '人民币', symbol: '¥', is_active: true },
  { id: 2, code: 'USD', name: '美元', symbol: '$', is_active: true },
];

describe('formatWithCurrencyList', () => {
  it('按币种管理同步输出符号与单位名称', () => {
    expect(formatWithCurrencyList(list, '1234.5', 'CNY')).toBe('¥1,234.50（人民币）');
    expect(formatWithCurrencyList(list, '10', 'USD')).toBe('$10.00（美元）');
  });

  it('币种不在主数据时只格式化金额，不伪造符号或单位名', () => {
    expect(formatWithCurrencyList(list, '20', 'EUR')).toBe('20.00');
    expect(formatWithCurrencyList(list, '20', null)).toBe('20.00');
  });

  it('空金额安全归一', () => {
    expect(formatWithCurrencyList(list, null, 'CNY')).toBe('¥0.00（人民币）');
  });
});
