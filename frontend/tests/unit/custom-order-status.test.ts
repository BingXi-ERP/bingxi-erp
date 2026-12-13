import { describe, it, expect } from 'vitest';
import {
  CUSTOM_ORDER_STATUSES,
  normalizeCustomOrderStatus,
  customOrderStatusLabelKey,
  customOrderStatusTagType,
} from '@/utils/custom-order-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('custom-order-status 定制订单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(CUSTOM_ORDER_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(CUSTOM_ORDER_STATUSES).size).toBe(CUSTOM_ORDER_STATUSES.length);
  });

  it('词表覆盖后端 11 态（含 lab_dip/quotation/change_pending）', () => {
    expect(CUSTOM_ORDER_STATUSES.length).toBe(11);
    expect(CUSTOM_ORDER_STATUSES).toContain('lab_dip');
    expect(CUSTOM_ORDER_STATUSES).toContain('quotation');
    expect(CUSTOM_ORDER_STATUSES).toContain('change_pending');
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of CUSTOM_ORDER_STATUSES) expect(normalizeCustomOrderStatus(s)).toBe(s);
  });

  it('normalize 对 undefined 返回 undefined（未加载不是脏数据）', () => {
    expect(normalizeCustomOrderStatus(undefined)).toBeUndefined();
  });

  it('normalize 对未知 token 与空串抛错（不静默兜底）', () => {
    expect(() => normalizeCustomOrderStatus('__bogus__')).toThrow();
    expect(() => normalizeCustomOrderStatus('')).toThrow();
  });

  it('normalize 拒绝大小写变体（后端写入值全小写）', () => {
    expect(() => normalizeCustomOrderStatus('DRAFT')).toThrow();
  });

  it('labelKey 对全部词表值返回非空字符串', () => {
    for (const s of CUSTOM_ORDER_STATUSES) {
      const key = customOrderStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect((key ?? '').length).toBeGreaterThan(0);
    }
  });

  it('labelKey 对 undefined 返回 undefined', () => {
    expect(customOrderStatusLabelKey(undefined)).toBeUndefined();
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of CUSTOM_ORDER_STATUSES) expect(TAG_TYPES).toContain(customOrderStatusTagType(s));
  });

  it('tagType 对 undefined 回落 info', () => {
    expect(customOrderStatusTagType(undefined)).toBe('info');
  });
});
