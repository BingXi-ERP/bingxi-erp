import { describe, it, expect } from 'vitest';
import {
  OUTSOURCING_ORDER_STATUS_VALUES,
  normalizeOutsourcingStatus,
  outsourcingStatusLabelKey,
  outsourcingStatusTagType,
} from '@/utils/outsourcing-status';

const TAG_TYPES = ['', 'primary', 'success', 'warning', 'info', 'danger'];

describe('outsourcing-status 委外订单状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(OUTSOURCING_ORDER_STATUS_VALUES.length).toBeGreaterThan(0);
    expect(new Set(OUTSOURCING_ORDER_STATUS_VALUES).size).toBe(
      OUTSOURCING_ORDER_STATUS_VALUES.length
    );
  });

  it('词表覆盖后端 7 态（含旧缺陷漏掉的 received）', () => {
    expect(OUTSOURCING_ORDER_STATUS_VALUES.length).toBe(7);
    expect(OUTSOURCING_ORDER_STATUS_VALUES).toContain('received');
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of OUTSOURCING_ORDER_STATUS_VALUES) expect(normalizeOutsourcingStatus(s)).toBe(s);
  });

  it('normalize 对 null/undefined/空串返回 undefined', () => {
    expect(normalizeOutsourcingStatus(null)).toBeUndefined();
    expect(normalizeOutsourcingStatus(undefined)).toBeUndefined();
    expect(normalizeOutsourcingStatus('')).toBeUndefined();
  });

  it('normalize 对未知 token 返回 undefined（渲染路径不抛错，只告警）', () => {
    expect(normalizeOutsourcingStatus('__bogus__')).toBeUndefined();
    expect(normalizeOutsourcingStatus('DRAFT')).toBeUndefined();
  });

  it('labelKey 覆盖全部词表值且落在 outsourcing.statusLabels 命名空间', () => {
    for (const s of OUTSOURCING_ORDER_STATUS_VALUES) {
      const key = outsourcingStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('outsourcing.statusLabels.')).toBe(true);
    }
  });

  it('labelKey/tagType 对缺失值回落 unknown 键与 info', () => {
    expect(outsourcingStatusLabelKey(null)).toBe('common.statusUnknown');
    expect(outsourcingStatusTagType(undefined)).toBe('info');
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of OUTSOURCING_ORDER_STATUS_VALUES) {
      expect(TAG_TYPES).toContain(outsourcingStatusTagType(s));
    }
  });
});
