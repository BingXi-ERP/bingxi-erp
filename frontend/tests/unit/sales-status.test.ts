import { describe, it, expect } from 'vitest';
import {
  SALES_ORDER_STATUSES,
  SALES_ORDER_CONVERTIBLE_TO_CONTRACT_STATUSES,
  normalizeSalesOrderStatus,
  salesStatusLabelKey,
  salesStatusTagType,
} from '@/utils/sales-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('sales-status 销售订单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(SALES_ORDER_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(SALES_ORDER_STATUSES).size).toBe(SALES_ORDER_STATUSES.length);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of SALES_ORDER_STATUSES) expect(normalizeSalesOrderStatus(s)).toBe(s);
  });

  it('normalize 对 undefined 返回 undefined（未加载不是脏数据）', () => {
    expect(normalizeSalesOrderStatus(undefined)).toBeUndefined();
  });

  it('normalize 对未知 token 与空串抛错（不静默兜底）', () => {
    expect(() => normalizeSalesOrderStatus('__bogus__')).toThrow();
    expect(() => normalizeSalesOrderStatus('')).toThrow();
  });

  it('normalize 拒绝大小写变体（后端写入值全小写）', () => {
    expect(() => normalizeSalesOrderStatus('DRAFT')).toThrow();
  });

  it('labelKey 对全部词表值返回非空字符串', () => {
    for (const s of SALES_ORDER_STATUSES) {
      const key = salesStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect((key ?? '').length).toBeGreaterThan(0);
    }
  });

  it('labelKey 对 undefined 返回 undefined', () => {
    expect(salesStatusLabelKey(undefined)).toBeUndefined();
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of SALES_ORDER_STATUSES) expect(TAG_TYPES).toContain(salesStatusTagType(s));
  });

  it('tagType 对 undefined 回落 info', () => {
    expect(salesStatusTagType(undefined)).toBe('info');
  });

  it('可转合同活跃态是主词表子集', () => {
    expect(SALES_ORDER_CONVERTIBLE_TO_CONTRACT_STATUSES.length).toBeGreaterThan(0);
    for (const s of SALES_ORDER_CONVERTIBLE_TO_CONTRACT_STATUSES) {
      expect(SALES_ORDER_STATUSES).toContain(s);
    }
  });
});
