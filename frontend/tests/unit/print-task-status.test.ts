import { describe, it, expect } from 'vitest';
import {
  PRINT_TASK_STATUSES,
  PRINT_TASK_TERMINAL_STATUSES,
  isPrintTaskTerminal,
  normalizePrintTaskStatus,
  printTaskStatusLabelKey,
  printTaskStatusTagType,
} from '@/constants/print-task-status';

describe('print-task-status 打印任务状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(PRINT_TASK_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(PRINT_TASK_STATUSES).size).toBe(PRINT_TASK_STATUSES.length);
  });

  it('终态词表是主词表子集且非空', () => {
    expect(PRINT_TASK_TERMINAL_STATUSES.length).toBeGreaterThan(0);
    for (const s of PRINT_TASK_TERMINAL_STATUSES) expect(PRINT_TASK_STATUSES).toContain(s);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of PRINT_TASK_STATUSES) expect(normalizePrintTaskStatus(s)).toBe(s);
  });

  it('normalize 对未知 token、空串与 null/undefined 抛错（不静默兜底）', () => {
    expect(() => normalizePrintTaskStatus('__bogus__')).toThrow();
    expect(() => normalizePrintTaskStatus('')).toThrow();
    expect(() => normalizePrintTaskStatus(null)).toThrow();
    expect(() => normalizePrintTaskStatus(undefined)).toThrow();
  });

  it('isPrintTaskTerminal 只对终态返回 true', () => {
    for (const s of PRINT_TASK_STATUSES) {
      expect(isPrintTaskTerminal(s)).toBe(PRINT_TASK_TERMINAL_STATUSES.includes(s));
    }
    expect(isPrintTaskTerminal('__bogus__')).toBe(false);
  });

  it('labelKey 覆盖全部词表值且落在 printTaskStatus 命名空间', () => {
    for (const s of PRINT_TASK_STATUSES) {
      const key = printTaskStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect(key.startsWith('printTaskStatus.')).toBe(true);
    }
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of PRINT_TASK_STATUSES) {
      expect(['warning', 'success', 'danger']).toContain(printTaskStatusTagType(s));
    }
  });

  it('tagType 映射：成功 success、失败 danger、在途 warning', () => {
    expect(printTaskStatusTagType('succeeded')).toBe('success');
    expect(printTaskStatusTagType('failed')).toBe('danger');
    expect(printTaskStatusTagType('pending')).toBe('warning');
    expect(printTaskStatusTagType('queued')).toBe('warning');
    expect(printTaskStatusTagType('dispatched')).toBe('warning');
  });
});
