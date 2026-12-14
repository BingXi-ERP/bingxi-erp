import { describe, it, expect } from 'vitest';
import {
  DYE_BATCH_LIFECYCLE_STATUSES,
  normalizeDyeBatchStatus,
  isDyeBatchStatus,
  dyeBatchStatusLabelKey,
  dyeBatchStatusTagType,
} from '@/utils/dye-batch-status';

const TAG_TYPES = ['', 'success', 'warning', 'info', 'danger'];

describe('dye-batch-status 缸号生命周期状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(DYE_BATCH_LIFECYCLE_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(DYE_BATCH_LIFECYCLE_STATUSES).size).toBe(DYE_BATCH_LIFECYCLE_STATUSES.length);
  });

  it('词表覆盖后端 16 态且全小写下划线', () => {
    expect(DYE_BATCH_LIFECYCLE_STATUSES.length).toBe(16);
    for (const s of DYE_BATCH_LIFECYCLE_STATUSES) expect(s).toBe(s.toLowerCase());
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of DYE_BATCH_LIFECYCLE_STATUSES) expect(normalizeDyeBatchStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined（列可空）', () => {
    expect(normalizeDyeBatchStatus(null)).toBeUndefined();
    expect(normalizeDyeBatchStatus(undefined)).toBeUndefined();
    expect(normalizeDyeBatchStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 与大写变体抛错（不静默兜底）', () => {
    expect(() => normalizeDyeBatchStatus('__bogus__')).toThrow();
    expect(() => normalizeDyeBatchStatus('DYEING')).toThrow();
  });

  it('isDyeBatchStatus 对全部词表值返回 true', () => {
    for (const s of DYE_BATCH_LIFECYCLE_STATUSES) expect(isDyeBatchStatus(s)).toBe(true);
  });

  it('isDyeBatchStatus 对缺省与未知取值返回 false（不抛错）', () => {
    expect(isDyeBatchStatus(null)).toBe(false);
    expect(isDyeBatchStatus(undefined)).toBe(false);
    expect(isDyeBatchStatus('')).toBe(false);
    expect(isDyeBatchStatus('__bogus__')).toBe(false);
  });

  it('labelKey 覆盖全部词表值且落在 dyeBatch.statusLabels 命名空间', () => {
    for (const s of DYE_BATCH_LIFECYCLE_STATUSES) {
      const key = dyeBatchStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('dyeBatch.statusLabels.')).toBe(true);
    }
  });

  it('labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(dyeBatchStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(dyeBatchStatusTagType(null)).toBe('info');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of DYE_BATCH_LIFECYCLE_STATUSES) {
      expect(TAG_TYPES).toContain(dyeBatchStatusTagType(s));
    }
  });
});
