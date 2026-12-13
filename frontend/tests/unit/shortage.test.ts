import { describe, it, expect } from 'vitest';
import {
  SHORTAGE_LEVEL_VALUES,
  SHORTAGE_LEVEL_LABEL_KEY,
  SHORTAGE_LEVEL_TAG_TYPE,
  SHORTAGE_COUNTED_LEVELS,
  SHORTAGE_ALERT_STATUS_VALUES,
  SHORTAGE_ALERT_STATUS_LABEL_KEY,
  SHORTAGE_ALERT_STATUS_TAG_TYPE,
  REPLENISHMENT_PRIORITY,
  REPLENISHMENT_PRIORITY_LABEL_KEY,
  REPLENISHMENT_PRIORITY_TAG_TYPE,
  nextShortageAlertStatus,
} from '@/constants/shortage';

const TAG_TYPES = ['primary', 'success', 'warning', 'info', 'danger'];

describe('shortage 缺料级别与预警状态纯函数', () => {
  it('级别词表非空且无重复，保持后端首字母大写原值', () => {
    expect(SHORTAGE_LEVEL_VALUES.length).toBeGreaterThan(0);
    expect(new Set(SHORTAGE_LEVEL_VALUES).size).toBe(SHORTAGE_LEVEL_VALUES.length);
    expect(SHORTAGE_LEVEL_VALUES).toEqual(['Critical', 'Severe', 'Warning', 'Normal']);
  });

  it('预警状态词表非空且无重复，保持后端小写原值', () => {
    expect(SHORTAGE_ALERT_STATUS_VALUES.length).toBeGreaterThan(0);
    expect(new Set(SHORTAGE_ALERT_STATUS_VALUES).size).toBe(SHORTAGE_ALERT_STATUS_VALUES.length);
    for (const s of SHORTAGE_ALERT_STATUS_VALUES) expect(s).toBe(s.toLowerCase());
  });

  it('级别文案键与配色表覆盖全部级别', () => {
    for (const level of SHORTAGE_LEVEL_VALUES) {
      expect(SHORTAGE_LEVEL_LABEL_KEY[level]).toBeDefined();
      expect(TAG_TYPES).toContain(SHORTAGE_LEVEL_TAG_TYPE[level]);
    }
  });

  it('预警状态文案键与配色表覆盖全部状态', () => {
    for (const s of SHORTAGE_ALERT_STATUS_VALUES) {
      expect(SHORTAGE_ALERT_STATUS_LABEL_KEY[s]).toBeDefined();
      expect(TAG_TYPES).toContain(SHORTAGE_ALERT_STATUS_TAG_TYPE[s]);
    }
  });

  it('补货优先级文案键与配色表覆盖全部优先级', () => {
    for (const p of Object.values(REPLENISHMENT_PRIORITY)) {
      expect(REPLENISHMENT_PRIORITY_LABEL_KEY[p]).toBeDefined();
      expect(TAG_TYPES).toContain(REPLENISHMENT_PRIORITY_TAG_TYPE[p]);
    }
  });

  it('汇总计数的级别是级别词表子集（Normal 不入清单）', () => {
    expect(SHORTAGE_COUNTED_LEVELS.length).toBeGreaterThan(0);
    for (const level of SHORTAGE_COUNTED_LEVELS) {
      expect(SHORTAGE_LEVEL_VALUES).toContain(level);
    }
    expect(SHORTAGE_COUNTED_LEVELS).not.toContain('Normal');
  });

  it('状态机按词表顺序推进到下一态', () => {
    for (let i = 0; i < SHORTAGE_ALERT_STATUS_VALUES.length - 1; i++) {
      expect(nextShortageAlertStatus(SHORTAGE_ALERT_STATUS_VALUES[i])).toBe(
        SHORTAGE_ALERT_STATUS_VALUES[i + 1]
      );
    }
  });

  it('终态 resolved 与词表外脏值均返回 null（不猜测推进目标）', () => {
    expect(nextShortageAlertStatus('resolved')).toBeNull();
    expect(nextShortageAlertStatus('__bogus__')).toBeNull();
    expect(nextShortageAlertStatus('pending')).toBeNull();
  });
});
