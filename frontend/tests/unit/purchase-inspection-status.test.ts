import { describe, it, expect } from 'vitest';
import {
  PURCHASE_INSPECTION_STATUSES,
  normalizePurchaseInspectionStatus,
  purchaseInspectionStatusLabelKey,
  purchaseInspectionStatusTagType,
} from '@/utils/purchase-inspection-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('purchase-inspection-status 采购质检状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(PURCHASE_INSPECTION_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PURCHASE_INSPECTION_STATUSES).size).toBe(PURCHASE_INSPECTION_STATUSES.length);
  });

  it('词表只有后端真实写入的两态（无 draft/rejected）', () => {
    expect(PURCHASE_INSPECTION_STATUSES).toEqual(['pending', 'completed']);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of PURCHASE_INSPECTION_STATUSES) {
      expect(normalizePurchaseInspectionStatus(s)).toBe(s);
    }
  });

  it('normalize 对 null/undefined/空串返回 undefined（列可空）', () => {
    expect(normalizePurchaseInspectionStatus(null)).toBeUndefined();
    expect(normalizePurchaseInspectionStatus(undefined)).toBeUndefined();
    expect(normalizePurchaseInspectionStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 抛错（不静默兜底）', () => {
    expect(() => normalizePurchaseInspectionStatus('__bogus__')).toThrow();
  });

  it('normalize 拒绝后端不存在的历史取值 draft/rejected', () => {
    expect(() => normalizePurchaseInspectionStatus('draft')).toThrow();
    expect(() => normalizePurchaseInspectionStatus('rejected')).toThrow();
  });

  it('labelKey 对全部词表值返回 purchaseInspection.filter.status 命名空间下的键', () => {
    for (const s of PURCHASE_INSPECTION_STATUSES) {
      const key = purchaseInspectionStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('purchaseInspection.filter.status.')).toBe(true);
    }
  });

  it('labelKey 对缺失值回落 common.statusUnknown', () => {
    expect(purchaseInspectionStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(purchaseInspectionStatusLabelKey(undefined)).toBe('common.statusUnknown');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PURCHASE_INSPECTION_STATUSES) {
      expect(TAG_TYPES).toContain(purchaseInspectionStatusTagType(s));
    }
  });

  it('tagType 对缺失值回落 info', () => {
    expect(purchaseInspectionStatusTagType(undefined)).toBe('info');
  });
});
