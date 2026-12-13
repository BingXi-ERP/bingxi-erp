import { describe, it, expect } from 'vitest';
import {
  PURCHASE_RETURN_STATUSES,
  normalizePurchaseReturnStatus,
  purchaseReturnStatusLabelKey,
  purchaseReturnStatusTagType,
} from '@/utils/purchase-return-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('purchase-return-status 采购退货状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(PURCHASE_RETURN_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PURCHASE_RETURN_STATUSES).size).toBe(PURCHASE_RETURN_STATUSES.length);
  });

  it('词表只含写入侧真实存在的四态（无 pending/completed）', () => {
    expect(PURCHASE_RETURN_STATUSES).toEqual(['draft', 'submitted', 'approved', 'rejected']);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of PURCHASE_RETURN_STATUSES) expect(normalizePurchaseReturnStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined（字段缺失不是脏数据）', () => {
    expect(normalizePurchaseReturnStatus(null)).toBeUndefined();
    expect(normalizePurchaseReturnStatus(undefined)).toBeUndefined();
    expect(normalizePurchaseReturnStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 抛错（不静默兜底）', () => {
    expect(() => normalizePurchaseReturnStatus('__bogus__')).toThrow();
  });

  it('normalize 拒绝后端不存在的历史取值 pending/completed', () => {
    expect(() => normalizePurchaseReturnStatus('pending')).toThrow();
    expect(() => normalizePurchaseReturnStatus('completed')).toThrow();
  });

  it('labelKey 对全部词表值返回 purchaseReturn.filter.status 命名空间下的键', () => {
    for (const s of PURCHASE_RETURN_STATUSES) {
      const key = purchaseReturnStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('purchaseReturn.filter.status.')).toBe(true);
    }
  });

  it('labelKey 对缺失值回落 common.statusUnknown', () => {
    expect(purchaseReturnStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(purchaseReturnStatusLabelKey(undefined)).toBe('common.statusUnknown');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PURCHASE_RETURN_STATUSES) {
      expect(TAG_TYPES).toContain(purchaseReturnStatusTagType(s));
    }
  });

  it('tagType 对缺失值回落 info', () => {
    expect(purchaseReturnStatusTagType(undefined)).toBe('info');
  });
});
