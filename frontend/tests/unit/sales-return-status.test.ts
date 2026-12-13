import { describe, it, expect } from 'vitest';
import {
  SALES_RETURN_STATUSES,
  normalizeSalesReturnStatus,
  salesReturnStatusLabelKey,
  salesReturnStatusTagType,
} from '@/utils/sales-return-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('sales-return-status 销售退货状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(SALES_RETURN_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(SALES_RETURN_STATUSES).size).toBe(SALES_RETURN_STATUSES.length);
  });

  it('词表保持后端大写形态（不得英文化或改大小写）', () => {
    for (const s of SALES_RETURN_STATUSES) expect(s).toBe(s.toUpperCase());
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of SALES_RETURN_STATUSES) expect(normalizeSalesReturnStatus(s)).toBe(s);
  });

  it('normalize 对 undefined 返回 undefined（未加载不是脏数据）', () => {
    expect(normalizeSalesReturnStatus(undefined)).toBeUndefined();
  });

  it('normalize 对未知 token 与空串抛错（不静默兜底）', () => {
    expect(() => normalizeSalesReturnStatus('__bogus__')).toThrow();
    expect(() => normalizeSalesReturnStatus('')).toThrow();
  });

  it('normalize 拒绝小写变体（与销售订单词表不同，不得归一大小写）', () => {
    expect(() => normalizeSalesReturnStatus('draft')).toThrow();
  });

  it('labelKey 对全部词表值返回非空字符串', () => {
    for (const s of SALES_RETURN_STATUSES) {
      const key = salesReturnStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect((key ?? '').length).toBeGreaterThan(0);
    }
  });

  it('labelKey 对 undefined 返回 undefined', () => {
    expect(salesReturnStatusLabelKey(undefined)).toBeUndefined();
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of SALES_RETURN_STATUSES) expect(TAG_TYPES).toContain(salesReturnStatusTagType(s));
  });

  it('tagType 对 undefined 回落 info', () => {
    expect(salesReturnStatusTagType(undefined)).toBe('info');
  });
});
