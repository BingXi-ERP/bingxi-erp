import { describe, it, expect } from 'vitest';
import { PERMISSION_ACTION_OPTIONS, permissionActionLabelKey } from '@/constants/permission-action';

describe('permission-action 权限动作词表纯函数', () => {
  it('候选非空且 value 无重复', () => {
    expect(PERMISSION_ACTION_OPTIONS.length).toBeGreaterThan(0);
    const values = PERMISSION_ACTION_OPTIONS.map(o => o.value);
    expect(new Set(values).size).toBe(values.length);
  });

  it('每个候选都带 system.permission.action 命名空间下的完整 labelKey', () => {
    for (const option of PERMISSION_ACTION_OPTIONS) {
      expect(typeof option.labelKey).toBe('string');
      expect(option.labelKey.startsWith('system.permission.action.')).toBe(true);
    }
  });

  it('labelKey 查询对全部候选 value 返回对应键', () => {
    for (const option of PERMISSION_ACTION_OPTIONS) {
      expect(permissionActionLabelKey(option.value)).toBe(option.labelKey);
    }
  });

  it('labelKey 查询对未知 token 返回 undefined（交由调用方原样显示并告警）', () => {
    expect(permissionActionLabelKey('__bogus__')).toBeUndefined();
    expect(permissionActionLabelKey('')).toBeUndefined();
  });
});
