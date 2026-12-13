import { describe, it, expect } from 'vitest';
import {
  PURCHASE_ORDER_STATUSES,
  normalizePurchaseOrderStatus,
  purchaseStatusLabelKey,
  purchaseStatusTagType,
} from '@/utils/purchase-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('purchase-status 采购订单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(PURCHASE_ORDER_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PURCHASE_ORDER_STATUSES).size).toBe(PURCHASE_ORDER_STATUSES.length);
  });

  it('词表保持后端大写形态（列表按原值精确匹配）', () => {
    for (const s of PURCHASE_ORDER_STATUSES) expect(s).toBe(s.toUpperCase());
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of PURCHASE_ORDER_STATUSES) expect(normalizePurchaseOrderStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined（字段缺失不是脏数据）', () => {
    expect(normalizePurchaseOrderStatus(null)).toBeUndefined();
    expect(normalizePurchaseOrderStatus(undefined)).toBeUndefined();
    expect(normalizePurchaseOrderStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 抛错（不静默兜底）', () => {
    expect(() => normalizePurchaseOrderStatus('__bogus__')).toThrow();
  });

  it('normalize 拒绝小写变体（后端不做大小写归一）', () => {
    expect(() => normalizePurchaseOrderStatus('draft')).toThrow();
  });

  it('labelKey 对全部词表值返回 purchase.statusLabels 命名空间下的键', () => {
    for (const s of PURCHASE_ORDER_STATUSES) {
      const key = purchaseStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('purchase.statusLabels.')).toBe(true);
    }
  });

  it('labelKey 对缺失值回落 common.statusUnknown', () => {
    expect(purchaseStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(purchaseStatusLabelKey(undefined)).toBe('common.statusUnknown');
    expect(purchaseStatusLabelKey('')).toBe('common.statusUnknown');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PURCHASE_ORDER_STATUSES) expect(TAG_TYPES).toContain(purchaseStatusTagType(s));
  });

  it('tagType 对缺失值回落 info', () => {
    expect(purchaseStatusTagType(undefined)).toBe('info');
  });
});
