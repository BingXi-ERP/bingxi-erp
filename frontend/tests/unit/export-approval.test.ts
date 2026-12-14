import { describe, it, expect } from 'vitest';
import {
  EXPORT_APPROVAL_STATUSES,
  EXPORT_APPROVAL_RESOURCE_TYPES,
  normalizeExportApprovalStatus,
  normalizeExportApprovalResourceType,
  exportApprovalStatusLabelKey,
  exportApprovalStatusTagType,
  exportApprovalResourceLabelKey,
} from '@/constants/export-approval';

const TAG_TYPES = ['success', 'warning', 'info', 'danger'];

describe('export-approval 敏感导出审批词表纯函数', () => {
  it('状态词表与资源类型词表均非空且无重复', () => {
    for (const list of [EXPORT_APPROVAL_STATUSES, EXPORT_APPROVAL_RESOURCE_TYPES]) {
      expect(list.length).toBeGreaterThan(0);
      expect(new Set(list).size).toBe(list.length);
    }
  });

  it('状态 normalize 对全部词表值恒等返回', () => {
    for (const s of EXPORT_APPROVAL_STATUSES) expect(normalizeExportApprovalStatus(s)).toBe(s);
  });

  it('状态 normalize 对未知 token、空串与大小写变体抛错（不静默兜底）', () => {
    expect(() => normalizeExportApprovalStatus('__bogus__')).toThrow();
    expect(() => normalizeExportApprovalStatus('')).toThrow();
    expect(() => normalizeExportApprovalStatus('PENDING')).toThrow();
  });

  it('资源类型 normalize 对全部词表值恒等返回', () => {
    for (const r of EXPORT_APPROVAL_RESOURCE_TYPES) {
      expect(normalizeExportApprovalResourceType(r)).toBe(r);
    }
  });

  it('资源类型 normalize 对未知 token 抛错', () => {
    expect(() => normalizeExportApprovalResourceType('__bogus__')).toThrow();
    expect(() => normalizeExportApprovalResourceType('inventory')).toThrow();
  });

  it('状态 labelKey 覆盖全部词表值且落在 exportApprovals 命名空间', () => {
    for (const s of EXPORT_APPROVAL_STATUSES) {
      const key = exportApprovalStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('exportApprovals.')).toBe(true);
    }
  });

  it('资源类型 labelKey 覆盖全部词表值且落在 exportApprovals.resourceType 命名空间', () => {
    for (const r of EXPORT_APPROVAL_RESOURCE_TYPES) {
      const key = exportApprovalResourceLabelKey(r);
      expect(typeof key).toBe('string');
      expect(key.startsWith('exportApprovals.resourceType.')).toBe(true);
    }
  });

  it('状态 tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of EXPORT_APPROVAL_STATUSES) {
      expect(TAG_TYPES).toContain(exportApprovalStatusTagType(s));
    }
  });

  it('状态 labelKey/tagType 对词表外取值抛错（键映射不做兜底）', () => {
    expect(() => exportApprovalStatusLabelKey('__bogus__')).toThrow();
    expect(() => exportApprovalStatusTagType('__bogus__')).toThrow();
  });
});
