import { describe, it, expect } from 'vitest';
import {
  INVENTORY_STOCK_STATUSES,
  INVENTORY_QUALITY_STATUSES,
  normalizeInventoryStockStatus,
  normalizeInventoryQualityStatus,
  stockStatusTagType,
  qualityStatusTagType,
} from '@/constants/stock-status';

const TAG_TYPES = ['success', 'warning', 'danger', 'info'];

describe('stock-status 库存批次状态纯函数', () => {
  it('两套中文词表非空且无重复', () => {
    for (const list of [INVENTORY_STOCK_STATUSES, INVENTORY_QUALITY_STATUSES]) {
      expect(list.length).toBeGreaterThan(0);
      expect(new Set(list).size).toBe(list.length);
    }
  });

  it('词表保持后端中文原值（禁止英文化）', () => {
    expect(INVENTORY_STOCK_STATUSES).toEqual(['正常', '报废', '已删除']);
    expect(INVENTORY_QUALITY_STATUSES).toEqual(['合格', '待检', '不合格']);
  });

  it('库存状态 normalize 对全部词表值恒等返回', () => {
    for (const s of INVENTORY_STOCK_STATUSES) expect(normalizeInventoryStockStatus(s)).toBe(s);
  });

  it('质量状态 normalize 对全部词表值恒等返回', () => {
    for (const s of INVENTORY_QUALITY_STATUSES) expect(normalizeInventoryQualityStatus(s)).toBe(s);
  });

  it('两套 normalize 对未知取值、空串与 undefined 抛错（不静默兜底）', () => {
    expect(() => normalizeInventoryStockStatus('__bogus__')).toThrow();
    expect(() => normalizeInventoryStockStatus('')).toThrow();
    expect(() => normalizeInventoryStockStatus(undefined)).toThrow();
    expect(() => normalizeInventoryQualityStatus('__bogus__')).toThrow();
    expect(() => normalizeInventoryQualityStatus(undefined)).toThrow();
  });

  it('两套 normalize 拒绝英文译文当作状态值', () => {
    expect(() => normalizeInventoryStockStatus('normal')).toThrow();
    expect(() => normalizeInventoryQualityStatus('pass')).toThrow();
  });

  it('库存状态着色覆盖全部词表值且为合法 tag 类型', () => {
    for (const s of INVENTORY_STOCK_STATUSES) {
      expect(TAG_TYPES).toContain(stockStatusTagType(s));
    }
  });

  it('质量状态着色覆盖全部词表值且为合法 tag 类型', () => {
    for (const s of INVENTORY_QUALITY_STATUSES) {
      expect(TAG_TYPES).toContain(qualityStatusTagType(s));
    }
  });

  it('着色对未知取值不抛错，回落 info（不打断整表渲染）', () => {
    expect(stockStatusTagType('__bogus__')).toBe('info');
    expect(stockStatusTagType(undefined)).toBe('info');
    expect(qualityStatusTagType('__bogus__')).toBe('info');
    expect(qualityStatusTagType(null)).toBe('info');
  });
});
