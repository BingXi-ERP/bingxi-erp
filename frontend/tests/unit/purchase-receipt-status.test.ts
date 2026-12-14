import { describe, it, expect } from 'vitest';
import {
  PURCHASE_RECEIPT_STATUSES,
  PURCHASE_RECEIPT_INSPECTION_STATUSES,
  normalizePurchaseReceiptStatus,
  normalizePurchaseReceiptInspectionStatus,
  purchaseReceiptStatusLabelKey,
  purchaseReceiptStatusTagType,
  purchaseReceiptInspectionStatusLabelKey,
  purchaseReceiptInspectionStatusTagType,
} from '@/utils/purchase-receipt-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('purchase-receipt-status 采购入库单两列状态纯函数', () => {
  it('入库状态词表非空、无重复且全大写', () => {
    expect(PURCHASE_RECEIPT_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PURCHASE_RECEIPT_STATUSES).size).toBe(PURCHASE_RECEIPT_STATUSES.length);
    for (const s of PURCHASE_RECEIPT_STATUSES) expect(s).toBe(s.toUpperCase());
  });

  it('质检状态词表非空、无重复且全大写', () => {
    expect(PURCHASE_RECEIPT_INSPECTION_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PURCHASE_RECEIPT_INSPECTION_STATUSES).size).toBe(
      PURCHASE_RECEIPT_INSPECTION_STATUSES.length
    );
    for (const s of PURCHASE_RECEIPT_INSPECTION_STATUSES) expect(s).toBe(s.toUpperCase());
  });

  it('入库状态 normalize 对全部词表值恒等返回', () => {
    for (const s of PURCHASE_RECEIPT_STATUSES) {
      expect(normalizePurchaseReceiptStatus(s)).toBe(s);
    }
  });

  it('入库状态 normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizePurchaseReceiptStatus(null)).toBeUndefined();
    expect(normalizePurchaseReceiptStatus(undefined)).toBeUndefined();
    expect(normalizePurchaseReceiptStatus('')).toBeUndefined();
  });

  it('入库状态 normalize 对未知 token 与小写变体抛错', () => {
    expect(() => normalizePurchaseReceiptStatus('__bogus__')).toThrow();
    expect(() => normalizePurchaseReceiptStatus('draft')).toThrow();
  });

  it('入库状态 labelKey 覆盖全部词表值且落在 purchaseReceipt.statusLabels 命名空间', () => {
    for (const s of PURCHASE_RECEIPT_STATUSES) {
      const key = purchaseReceiptStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('purchaseReceipt.statusLabels.')).toBe(true);
    }
  });

  it('入库状态 labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(purchaseReceiptStatusLabelKey(undefined)).toBe('common.statusUnknown');
    expect(purchaseReceiptStatusTagType(undefined)).toBe('info');
  });

  it('入库状态 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PURCHASE_RECEIPT_STATUSES) {
      expect(TAG_TYPES).toContain(purchaseReceiptStatusTagType(s));
    }
  });

  it('质检状态 normalize 对全部词表值恒等返回', () => {
    for (const s of PURCHASE_RECEIPT_INSPECTION_STATUSES) {
      expect(normalizePurchaseReceiptInspectionStatus(s)).toBe(s);
    }
  });

  it('质检状态 normalize 对缺失值返回 undefined、对未知 token 抛错', () => {
    expect(normalizePurchaseReceiptInspectionStatus(null)).toBeUndefined();
    expect(normalizePurchaseReceiptInspectionStatus('')).toBeUndefined();
    expect(() => normalizePurchaseReceiptInspectionStatus('__bogus__')).toThrow();
    expect(() => normalizePurchaseReceiptInspectionStatus('passed')).toThrow();
  });

  it('质检状态 labelKey 覆盖全部词表值且落在 purchaseReceipt.inspectionLabels 命名空间', () => {
    for (const s of PURCHASE_RECEIPT_INSPECTION_STATUSES) {
      const key = purchaseReceiptInspectionStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('purchaseReceipt.inspectionLabels.')).toBe(true);
    }
  });

  it('质检状态 tagType 对全部词表值返回合法 tag 类型、缺失值回落 info', () => {
    for (const s of PURCHASE_RECEIPT_INSPECTION_STATUSES) {
      expect(TAG_TYPES).toContain(purchaseReceiptInspectionStatusTagType(s));
    }
    expect(purchaseReceiptInspectionStatusTagType(undefined)).toBe('info');
  });
});
