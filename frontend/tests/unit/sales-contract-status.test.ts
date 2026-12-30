import { describe, it, expect } from 'vitest';
import {
  SALES_CONTRACT_STATUSES,
  normalizeSalesContractStatus,
  salesContractStatusLabelKey,
  salesContractStatusTagType,
} from '@/utils/sales-contract-status';

import contractTableSource from '@/views/sales-contract/components/SalesContractTable.vue?raw';
import contractPageSource from '@/views/sales-contract/index.vue?raw';
import contractProcessSource from '@/views/sales-contract/composables/useScProc.ts?raw';

const TAG_TYPES = ['success', 'info', 'danger'];

// Source contracts complement runtime CI without replacing the persisted backend transition.
describe('sales contract cancellation wiring', () => {
  it('offers termination and voiding only for the backend cancellable states and permission', () => {
    expect(contractTableSource).toContain("row.status === 'draft' || row.status === 'active'");
    expect(contractTableSource).toContain('can(PERMISSIONS.SALES_CONTRACT_CANCEL)');
    expect(contractTableSource).toContain("'salesContract.table.buttonTerminate'");
    expect(contractTableSource).toContain("'salesContract.table.buttonVoid'");
    expect(contractTableSource).toContain("emit('cancel', row)");
    expect(contractPageSource).toContain('@cancel="scProc.handleCancel"');
  });

  it('requires a reason, awaits persistence before refresh and handles failures', () => {
    const handler = contractProcessSource.slice(
      contractProcessSource.indexOf('const handleCancel ='),
      contractProcessSource.indexOf('const handleExecute =')
    );
    expect(handler).toContain('await promptCancelReason()');
    expect(handler).toContain('if (reason === null) return');
    expect(handler).toContain('await cancelSalesContract(row.id, reason)');
    expect(handler.indexOf('await refresh.getList()')).toBeGreaterThan(
      handler.indexOf('await cancelSalesContract(row.id, reason)')
    );
    expect(handler).toContain('if (isDialogDismissal(error)) return');
    expect(handler).toContain('logger.error(');
    expect(handler).toContain('isGlobalErrorShown(error)');
  });
});

describe('sales-contract-status 销售合同状态纯函数', () => {
  it('词表非空且无重复', () => {
    expect(SALES_CONTRACT_STATUSES.length).toBeGreaterThan(0);
    expect(new Set(SALES_CONTRACT_STATUSES).size).toBe(SALES_CONTRACT_STATUSES.length);
  });

  it('normalize 对全部词表值恒等返回', () => {
    for (const s of SALES_CONTRACT_STATUSES) expect(normalizeSalesContractStatus(s)).toBe(s);
  });

  it('normalize 对 undefined 返回 undefined（合同尚未加载）', () => {
    expect(normalizeSalesContractStatus(undefined)).toBeUndefined();
  });

  it('normalize 对未知 token 与空串抛错（不静默兜底）', () => {
    expect(() => normalizeSalesContractStatus('__bogus__')).toThrow();
    expect(() => normalizeSalesContractStatus('')).toThrow();
  });

  it('normalize 拒绝后端不存在的历史取值 pending/completed', () => {
    expect(() => normalizeSalesContractStatus('pending')).toThrow();
    expect(() => normalizeSalesContractStatus('completed')).toThrow();
  });

  it('labelKey 对全部词表值返回非空字符串', () => {
    for (const s of SALES_CONTRACT_STATUSES) {
      const key = salesContractStatusLabelKey(s);
      expect(typeof key).toBe('string');
      expect((key ?? '').length).toBeGreaterThan(0);
    }
  });

  it('labelKey 对 undefined 返回 undefined', () => {
    expect(salesContractStatusLabelKey(undefined)).toBeUndefined();
  });

  it('tagType 对全部词表值返回合法 tag 类型', () => {
    for (const s of SALES_CONTRACT_STATUSES) {
      expect(TAG_TYPES).toContain(salesContractStatusTagType(s));
    }
  });

  it('tagType 对 undefined 回落 info', () => {
    expect(salesContractStatusTagType(undefined)).toBe('info');
  });
});
