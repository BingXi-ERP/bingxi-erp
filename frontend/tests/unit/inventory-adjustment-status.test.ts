import { describe, it, expect } from 'vitest';
import {
  INVENTORY_ADJUSTMENT_STATUSES,
  normalizeInventoryAdjustmentStatus,
  inventoryAdjustmentStatusLabelKey,
  inventoryAdjustmentStatusTagType,
} from '@/utils/inventory-adjustment-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('inventory-adjustment-status 库存调整单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(INVENTORY_ADJUSTMENT_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(INVENTORY_ADJUSTMENT_STATUSES).size).toBe(INVENTORY_ADJUSTMENT_STATUSES.length);
  });

  it('词表只有后端真实写入的三态（无 submitted/completed）', () => {
    expect(INVENTORY_ADJUSTMENT_STATUSES).toEqual(['pending', 'approved', 'rejected']);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of INVENTORY_ADJUSTMENT_STATUSES) {
      expect(normalizeInventoryAdjustmentStatus(s)).toBe(s);
    }
  });

  it('normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeInventoryAdjustmentStatus(null)).toBeUndefined();
    expect(normalizeInventoryAdjustmentStatus(undefined)).toBeUndefined();
    expect(normalizeInventoryAdjustmentStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 与历史取值 submitted/completed 抛错', () => {
    expect(() => normalizeInventoryAdjustmentStatus('__bogus__')).toThrow();
    expect(() => normalizeInventoryAdjustmentStatus('submitted')).toThrow();
    expect(() => normalizeInventoryAdjustmentStatus('completed')).toThrow();
  });

  it('labelKey 覆盖全部词表值且落在 inventoryAdjustment.listTab 命名空间', () => {
    for (const s of INVENTORY_ADJUSTMENT_STATUSES) {
      const key = inventoryAdjustmentStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('inventoryAdjustment.listTab.')).toBe(true);
    }
  });

  it('labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(inventoryAdjustmentStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(inventoryAdjustmentStatusTagType(undefined)).toBe('info');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of INVENTORY_ADJUSTMENT_STATUSES) {
      expect(TAG_TYPES).toContain(inventoryAdjustmentStatusTagType(s));
    }
  });
});
