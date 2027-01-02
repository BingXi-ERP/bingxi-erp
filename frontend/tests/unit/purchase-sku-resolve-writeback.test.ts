/**
 * B2 根因锁：「SKU 对照尚未解析」一直显示的写回竞态。
 *
 * 根因：PurchaseCreateDialog 的 localForm 是父层表单的深克隆，本地任何编辑都会
 * emit update:form 用整体克隆替换父层 createForm；解析请求在途时，handleColorSelect
 * 捕获的行引用就此脱离当前表单，响应写进旧对象，界面上的行永远停在「尚未解析」。
 *
 * 修复后行为（本文件锁死）：
 * 1. withLiveResolveFields：回写前把父层现值的解析三件套带进 payload，克隆不得回拨状态；
 * 2. handleColorSelect 落地时按行号重取活行 + 行内序号守卫，表单被整体替换后结果仍
 *    落到当前对象；过期响应（换产品/色号/供应商后旧请求回来）一律丢弃；
 * 3. 清态分支（三要素不齐、换供应商不再重发）同样递增序号，在途旧响应作废。
 */
import { describe, expect, it, vi, beforeEach } from 'vitest';
import {
  useCreate,
  withLiveResolveFields,
  type CreateFormData,
} from '@/views/purchase/composables/useCreate';

const mockResolve = vi.fn();

vi.mock('@/api/sku-mapping', () => ({
  resolveSkuMapping: (...args: unknown[]) => mockResolve(...args),
}));

vi.mock('@/api/purchase', () => ({
  createPurchaseOrder: vi.fn().mockResolvedValue({ data: { id: 1 } }),
}));

type Deferred = { promise: Promise<unknown>; resolve: (v: unknown) => void };
const deferred = (): Deferred => {
  let resolveFn: (v: unknown) => void = () => {};
  const promise = new Promise<unknown>(r => {
    resolveFn = r;
  });
  return { promise, resolve: (v: unknown) => resolveFn(v) };
};

const makeForm = (over: Partial<CreateFormData> = {}): CreateFormData => ({
  supplier_id: 5,
  order_date: '2026-01-01',
  required_date: '',
  remark: '',
  warehouse_id: 1,
  department_id: 1,
  items: [
    {
      product_id: 1,
      color_id: 2,
      quantity: 1,
      unit_price: undefined,
      tax_rate: undefined,
      subtotal: 0,
      quantity_tolerance_pct: undefined,
      resolved: null,
      resolve_error: null,
      resolve_state: 'idle',
    },
  ],
  ...over,
});

const RESOLVED = {
  mapping_id: 9,
  supplier_product_id: 9,
  supplier_product_color_id: 9,
  supplier_product_code: 'SP-001',
  supplier_color_no: 'S-C',
  supplier_price: '12.50',
  lead_time: 7,
};

const okResponse = () => ({
  data: RESOLVED,
});

beforeEach(() => {
  mockResolve.mockReset();
});

describe('withLiveResolveFields', () => {
  it('回写 payload 前用父层现值覆盖克隆里过期的解析三件套', () => {
    const live = makeForm();
    live.items[0].resolve_state = 'resolving';
    live.items[0].resolved = {
      supplier_product_code: 'SP-001',
      supplier_color_no: 'S-C',
      supplier_price: '12.50',
    };
    // 模拟对话框深克隆：三件套停在发请求前的旧值
    const payload = makeForm();
    withLiveResolveFields(payload, live);
    expect(payload.items[0].resolve_state).toBe('resolving');
    expect(payload.items[0].resolved?.supplier_product_code).toBe('SP-001');
  });

  it('payload 行数多于 live 时多余行保持原样，不越界取值', () => {
    const live = makeForm();
    live.items[0].resolve_state = 'done';
    const payload = makeForm();
    payload.items.push(makeForm().items[0]);
    withLiveResolveFields(payload, live);
    expect(payload.items[0].resolve_state).toBe('done');
    expect(payload.items[1].resolve_state).toBe('idle');
  });
});

describe('采购新建：解析结果写回竞态', () => {
  it('表单在途被整体替换后，解析结果仍落到当前活行（不再卡「尚未解析」）', async () => {
    const c = useCreate(() => [], vi.fn());
    c.createForm.value = makeForm();
    const pending = deferred();
    mockResolve.mockReturnValueOnce(pending.promise);

    c.handleColorSelect(0, { supplier_id: 5, product_id: 1, color_id: 2, color_no: 'C' });
    expect(c.createForm.value.items[0].resolve_state).toBe('resolving');

    // 模拟对话框回写：用「发请求前旧值」的深克隆整体替换父层表单
    const staleClone = makeForm();
    c.createForm.value = withLiveResolveFields(staleClone, c.createForm.value);

    pending.resolve(okResponse());
    await pending.promise;
    await vi.waitFor(() => {
      expect(c.createForm.value.items[0].resolve_state).toBe('done');
    });
    expect(c.createForm.value.items[0].resolved?.supplier_product_code).toBe('SP-001');
    // 协议价随行带出
    expect(c.createForm.value.items[0].unit_price).toBe(12.5);
  });

  it('旧供应商的在途响应被序号守卫丢弃，新供应商结果正常落地', async () => {
    const c = useCreate(() => [], vi.fn());
    c.createForm.value = makeForm({ supplier_id: 5 });
    const first = deferred();
    const second = deferred();
    mockResolve.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);

    c.handleColorSelect(0, { supplier_id: 5, product_id: 1, color_id: 2, color_no: 'C' });
    // 换供应商：旧请求仍在途，重发解析
    c.handleSupplierChange(6);
    expect(mockResolve).toHaveBeenCalledTimes(2);
    expect(mockResolve.mock.calls[1][0]).toMatchObject({ supplier_id: 6 });

    // 旧（供应商 5）响应先回来：被丢弃，不得把旧供应商标识挂到当前行
    first.resolve(okResponse());
    await first.promise;
    expect(c.createForm.value.items[0].resolved).toBeNull();
    expect(c.createForm.value.items[0].resolve_state).toBe('resolving');

    second.resolve(okResponse());
    await vi.waitFor(() => {
      expect(c.createForm.value.items[0].resolve_state).toBe('done');
    });
    expect(c.createForm.value.items[0].resolved?.supplier_product_code).toBe('SP-001');
  });

  it('换产品后在途响应作废：清态分支递增序号，旧响应不落地', async () => {
    const c = useCreate(() => [], vi.fn());
    c.createForm.value = makeForm();
    const pending = deferred();
    mockResolve.mockReturnValueOnce(pending.promise);
    c.handleColorSelect(0, { supplier_id: 5, product_id: 1, color_id: 2, color_no: 'C' });

    // 换产品：清色号与解析状态，作废在途
    c.handleProductSelect(0);
    c.createForm.value.items[0].product_id = 7;
    pending.resolve(okResponse());
    await pending.promise;
    await new Promise(r => setTimeout(r, 0));
    expect(c.createForm.value.items[0].resolved).toBeNull();
    expect(c.createForm.value.items[0].resolve_state).toBe('idle');
  });

  it('清供应商后在途响应作废', async () => {
    const c = useCreate(() => [], vi.fn());
    c.createForm.value = makeForm();
    const pending = deferred();
    mockResolve.mockReturnValueOnce(pending.promise);
    c.handleColorSelect(0, { supplier_id: 5, product_id: 1, color_id: 2, color_no: 'C' });

    // 供应商被清空：走 else 清态分支并递增序号
    c.handleSupplierChange(undefined);
    pending.resolve(okResponse());
    await pending.promise;
    await new Promise(r => setTimeout(r, 0));
    expect(c.createForm.value.items[0].resolved).toBeNull();
    expect(c.createForm.value.items[0].resolve_state).toBe('idle');
  });

  it('解析被后端拒绝时，原因写入当前活行并收口为 done', async () => {
    const c = useCreate(() => [], vi.fn());
    c.createForm.value = makeForm();
    mockResolve.mockRejectedValueOnce({
      response: {
        data: {
          message: '该产品与当前供应商尚未建立SKU对照，请先在SKU对照表新增对照后再转采购',
        },
      },
    });
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    await c.handleColorSelect(0, { supplier_id: 5, product_id: 1, color_id: 2, color_no: 'C' });
    spy.mockRestore();
    expect(c.createForm.value.items[0].resolve_state).toBe('done');
    expect(c.createForm.value.items[0].resolve_error).toContain('尚未建立SKU对照');
  });
});
