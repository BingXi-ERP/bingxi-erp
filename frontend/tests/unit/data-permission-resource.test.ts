import { describe, it, expect } from 'vitest';
import {
  DATA_PERMISSION_RESOURCE_TYPE_OPTIONS,
  FALLBACK_DATA_PERMISSION_RESOURCE_TYPES,
  dataPermissionResourceTypeLabelKey,
} from '@/constants/data-permission-resource';

describe('data-permission-resource 数据权限资源词表纯函数', () => {
  it('兜底候选非空且 value 无重复', () => {
    expect(DATA_PERMISSION_RESOURCE_TYPE_OPTIONS.length).toBeGreaterThan(0);
    const values = DATA_PERMISSION_RESOURCE_TYPE_OPTIONS.map(o => o.value);
    expect(new Set(values).size).toBe(values.length);
  });

  it('纯 token 列表与候选选项逐项一致', () => {
    expect(FALLBACK_DATA_PERMISSION_RESOURCE_TYPES).toEqual(
      DATA_PERMISSION_RESOURCE_TYPE_OPTIONS.map(o => o.value)
    );
  });

  it('每个候选都带 dataPermission.resourceType 命名空间下的完整 labelKey', () => {
    for (const option of DATA_PERMISSION_RESOURCE_TYPE_OPTIONS) {
      expect(typeof option.labelKey).toBe('string');
      expect(option.labelKey.startsWith('dataPermission.resourceType.')).toBe(true);
    }
  });

  it('labelKey 查询对全部候选 value 返回对应键', () => {
    for (const option of DATA_PERMISSION_RESOURCE_TYPE_OPTIONS) {
      expect(dataPermissionResourceTypeLabelKey(option.value)).toBe(option.labelKey);
    }
  });

  it('labelKey 查询对未知 token 返回 undefined（不猜含义）', () => {
    expect(dataPermissionResourceTypeLabelKey('__bogus__')).toBeUndefined();
    expect(dataPermissionResourceTypeLabelKey('inventory')).toBeUndefined();
  });
});
