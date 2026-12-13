import { describe, it, expect } from 'vitest';
import {
  INVENTORY_TRANSFER_STATUSES,
  normalizeInventoryTransferStatus,
  inventoryTransferStatusLabelKey,
  inventoryTransferStatusTagType,
} from '@/utils/inventory-transfer-status';

const TAG_TYPES = ['success', 'warning', 'info', 'primary', 'danger'];

describe('inventory-transfer-status 库存调拨单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(INVENTORY_TRANSFER_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(INVENTORY_TRANSFER_STATUSES).size).toBe(INVENTORY_TRANSFER_STATUSES.length);
  });

  it('词表为 pending/approved/rejected/shipped/completed（无 draft/executed）', () => {
    expect(INVENTORY_TRANSFER_STATUSES).toEqual([
      'pending',
      'approved',
      'rejected',
      'shipped',
      'completed',
    ]);
    expect(INVENTORY_TRANSFER_STATUSES).not.toContain('draft');
    expect(INVENTORY_TRANSFER_STATUSES).not.toContain('executed');
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of INVENTORY_TRANSFER_STATUSES) {
      expect(normalizeInventoryTransferStatus(s)).toBe(s);
    }
  });

  it('normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeInventoryTransferStatus(null)).toBeUndefined();
    expect(normalizeInventoryTransferStatus(undefined)).toBeUndefined();
    expect(normalizeInventoryTransferStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 与后端不存在的历史取值抛错', () => {
    expect(() => normalizeInventoryTransferStatus('__bogus__')).toThrow();
    expect(() => normalizeInventoryTransferStatus('executed')).toThrow();
  });

  it('labelKey 覆盖全部词表值且落在 inventoryTransfer.transferList.status 命名空间', () => {
    for (const s of INVENTORY_TRANSFER_STATUSES) {
      const key = inventoryTransferStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('inventoryTransfer.transferList.status.')).toBe(true);
    }
  });

  it('labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(inventoryTransferStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(inventoryTransferStatusTagType(undefined)).toBe('info');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of INVENTORY_TRANSFER_STATUSES) {
      expect(TAG_TYPES).toContain(inventoryTransferStatusTagType(s));
    }
  });
});
