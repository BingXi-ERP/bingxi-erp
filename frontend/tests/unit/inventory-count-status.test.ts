import { describe, it, expect } from 'vitest';
import {
  INVENTORY_COUNT_STATUSES,
  normalizeInventoryCountStatus,
  inventoryCountStatusLabelKey,
  inventoryCountStatusTagType,
} from '@/utils/inventory-count-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('inventory-count-status 库存盘点单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(INVENTORY_COUNT_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(INVENTORY_COUNT_STATUSES).size).toBe(INVENTORY_COUNT_STATUSES.length);
  });

  it('词表为 pending/in_review/completed 且不含 in_progress', () => {
    expect(INVENTORY_COUNT_STATUSES).toEqual(['pending', 'in_review', 'completed']);
    expect(INVENTORY_COUNT_STATUSES).not.toContain('in_progress');
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of INVENTORY_COUNT_STATUSES) expect(normalizeInventoryCountStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeInventoryCountStatus(null)).toBeUndefined();
    expect(normalizeInventoryCountStatus(undefined)).toBeUndefined();
    expect(normalizeInventoryCountStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 与后端不存在的 in_progress 抛错', () => {
    expect(() => normalizeInventoryCountStatus('__bogus__')).toThrow();
    expect(() => normalizeInventoryCountStatus('in_progress')).toThrow();
  });

  it('labelKey 覆盖全部词表值且落在 inventoryCount.listTab.statusLabel 命名空间', () => {
    for (const s of INVENTORY_COUNT_STATUSES) {
      const key = inventoryCountStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('inventoryCount.listTab.statusLabel.')).toBe(true);
    }
  });

  it('labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(inventoryCountStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(inventoryCountStatusTagType(undefined)).toBe('info');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of INVENTORY_COUNT_STATUSES) {
      expect(TAG_TYPES).toContain(inventoryCountStatusTagType(s));
    }
  });
});
