import { describe, it, expect } from 'vitest';
import {
  PORTAL_RETURN_STATUSES,
  PORTAL_PAYMENT_STATUSES,
  PORTAL_RECONCILIATION_STATUS,
  normalizePortalReturnStatus,
  normalizePortalPaymentStatus,
  portalReturnStatusLabelKey,
  portalReturnStatusTagType,
  portalPaymentStatusLabelKey,
  portalPaymentStatusTagType,
  portalReconciliationStatusLabelKey,
} from '@/utils/portal-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'primary', 'danger'];

describe('portal-status 客户门户三套状态纯函数', () => {
  it('退货/收款词表均非空且无重复', () => {
    for (const list of [PORTAL_RETURN_STATUSES, PORTAL_PAYMENT_STATUSES]) {
      expect(list.length).toBeGreaterThan(0);
      expect(new Set(list).size).toBe(list.length);
    }
  });

  it('退货词表保持后端全大写、收款词表保持全小写（大小写混用是刻意的）', () => {
    for (const s of PORTAL_RETURN_STATUSES) expect(s).toBe(s.toUpperCase());
    for (const s of PORTAL_PAYMENT_STATUSES) expect(s).toBe(s.toLowerCase());
  });

  it('退货 normalize 对全部词表值恒等返回', () => {
    for (const s of PORTAL_RETURN_STATUSES) expect(normalizePortalReturnStatus(s)).toBe(s);
  });

  it('收款 normalize 对全部词表值恒等返回', () => {
    for (const s of PORTAL_PAYMENT_STATUSES) expect(normalizePortalPaymentStatus(s)).toBe(s);
  });

  it('两套 normalize 对 null/undefined/空串返回 undefined', () => {
    for (const value of [null, undefined, '']) {
      expect(normalizePortalReturnStatus(value)).toBeUndefined();
      expect(normalizePortalPaymentStatus(value)).toBeUndefined();
    }
  });

  it('两套 normalize 对未知 token 抛错（不静默兜底）', () => {
    expect(() => normalizePortalReturnStatus('__bogus__')).toThrow();
    expect(() => normalizePortalPaymentStatus('__bogus__')).toThrow();
  });

  it('两套 normalize 拒绝大小写改写', () => {
    expect(() => normalizePortalReturnStatus('draft')).toThrow();
    expect(() => normalizePortalPaymentStatus('PENDING')).toThrow();
  });

  it('退货 labelKey 覆盖全部词表值且落在 portal.returnStatus 命名空间', () => {
    for (const s of PORTAL_RETURN_STATUSES) {
      const key = portalReturnStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('portal.returnStatus.')).toBe(true);
    }
  });

  it('收款 labelKey 覆盖全部词表值且落在 portal.paymentStatus 命名空间', () => {
    for (const s of PORTAL_PAYMENT_STATUSES) {
      const key = portalPaymentStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('portal.paymentStatus.')).toBe(true);
    }
  });

  it('两套 labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(portalReturnStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(portalPaymentStatusLabelKey(undefined)).toBe('common.statusUnknown');
    expect(portalReturnStatusTagType(undefined)).toBe('info');
    expect(portalPaymentStatusTagType(null)).toBe('info');
  });

  it('两套 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PORTAL_RETURN_STATUSES) {
      expect(TAG_TYPES).toContain(portalReturnStatusTagType(s));
    }
    for (const s of PORTAL_PAYMENT_STATUSES) {
      expect(TAG_TYPES).toContain(portalPaymentStatusTagType(s));
    }
  });

  it('对账状态文案对词表内取值返回 portal.reconciliationStatus 前缀键', () => {
    for (const s of Object.values(PORTAL_RECONCILIATION_STATUS)) {
      const key = portalReconciliationStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect((key ?? '').startsWith('portal.reconciliationStatus.')).toBe(true);
    }
  });

  it('对账状态文案对缺失值与词表外取值返回 undefined（不抛错，列表仍可读）', () => {
    expect(portalReconciliationStatusLabelKey(null)).toBeUndefined();
    expect(portalReconciliationStatusLabelKey('')).toBeUndefined();
    expect(portalReconciliationStatusLabelKey('__bogus__')).toBeUndefined();
  });
});
