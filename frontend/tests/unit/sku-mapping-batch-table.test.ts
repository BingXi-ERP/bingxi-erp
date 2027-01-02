/**
 * B2(a)：SKU 对照批量录入的可编辑表格行为锁。
 *
 * 锁定 useSkuMappingBatch 的界面行为口径：
 * - 复制行：供应商侧字段随行复制，我方色号（行主键列）清空待选，新行插在原行下方；
 * - Excel 粘贴拆列：按行/列拆开落进已有色号行/空行/新增行，色号找不到如实上报不静默丢弃；
 * - 供应商色号选中后颜色名称自动带出（含远程搜索换页后的 label 缓存回补）；
 * - 备注随请求体 remarks 上送（后端 CreateMappingRequest 同名字段）。
 *
 * 调用方：vitest（tests/unit，CI vitest job）。
 * 入参：仅 mock @/api/sku-mapping 与 @/api/supplier-product 两个取数模块，不访问网络。
 * 传给谁：纯断言，无下游；不落盘。
 */
import { defineComponent, h } from 'vue';
import { mount } from '@vue/test-utils';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import {
  useSkuMappingBatch,
  type SkuMappingBatchProc,
} from '@/views/sku-mapping/composables/useSkuMappingBatch';
import { batchCreateSkuMappings, getProductColors, getSkuMappingList } from '@/api/sku-mapping';
import { getSupplierProductColorList, getSupplierProductList } from '@/api/supplier-product';

vi.mock('@/api/sku-mapping', () => ({
  batchCreateSkuMappings: vi.fn(),
  getProductColors: vi.fn(),
  getSkuMappingList: vi.fn(),
}));

vi.mock('@/api/supplier-product', () => ({
  getSupplierProductColorList: vi.fn(),
  getSupplierProductList: vi.fn(),
}));

const mockGetProductColors = vi.mocked(getProductColors);
const mockGetSkuMappingList = vi.mocked(getSkuMappingList);
const mockBatchCreate = vi.mocked(batchCreateSkuMappings);
const mockSupplierColors = vi.mocked(getSupplierProductColorList);

let proc: SkuMappingBatchProc;

const Host = defineComponent({
  setup() {
    proc = useSkuMappingBatch(vi.fn());
    return () => h('div');
  },
});

const COLORS = [
  { id: 11, color_no: 'C01', color_name: '红', is_enabled: true },
  { id: 12, color_no: 'C02', color_name: '蓝', is_enabled: true },
] as unknown as Awaited<ReturnType<typeof getProductColors>>['data'];

const SUPPLIER_COLORS = [
  {
    id: 31,
    supplier_product_id: 21,
    color_no: 'S01',
    color_name: '大红',
    pantone_code: null,
    extra_cost: '0.00',
    is_enabled: true,
    created_at: '',
    updated_at: '',
    remarks: null,
  },
];

async function boot() {
  mockGetProductColors.mockResolvedValue({ data: COLORS } as never);
  mockGetSkuMappingList.mockResolvedValue({
    data: { total: 0, page: 1, page_size: 100, items: [] },
  } as never);
  mockSupplierColors.mockResolvedValue({
    data: { total: 1, page: 1, page_size: 50, items: SUPPLIER_COLORS },
  } as never);
  vi.mocked(getSupplierProductList).mockResolvedValue({
    data: {
      total: 1,
      page: 1,
      page_size: 50,
      items: [{ id: 21, supplier_id: 2, product_code: 'SP1', product_name: '品' }],
    },
  } as never);
  mount(Host);
  await proc.handleHeadProductChange(1);
  await proc.handleHeadSupplierChange(2);
  await proc.handleHeadSupplierProductChange(21);
  // 勾选两个我方色号生成录入行（表头勾选即批量生成行的既有口径）
  proc.selectedColorIds.value = [11, 12];
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe('复制行', () => {
  it('供应商侧字段与备注随行复制，我方色号清空待选，新行插在原行下方且 _key 不同', async () => {
    await boot();
    proc.rows[0].supplier_price = '12.5';
    proc.rows[0].remarks = '备注A';
    proc.applyRowSupplierColor(proc.rows[0], 31);

    const srcKey = proc.rows[0]._key;
    proc.copyRow(srcKey);

    expect(proc.rows.length).toBe(3);
    const copy = proc.rows[1];
    expect(copy._key).not.toBe(srcKey);
    expect(copy.supplier_price).toBe('12.5');
    expect(copy.remarks).toBe('备注A');
    expect(copy.supplier_product_color_id).toBe(31);
    expect(copy.supplier_color_no).toBe('S01');
    expect(copy.product_color_id).toBeNull();
    expect(copy.color_no).toBe('');
    // 原行不动
    expect(proc.rows[0]._key).toBe(srcKey);
    expect(proc.rows[0].product_color_id).toBe(11);
  });
});

describe('Excel 粘贴拆列', () => {
  it('按列序拆行落点：已有色号行覆盖、空行复用、超量追加，未知色号如实上报', async () => {
    await boot();
    const text = [
      'C01\tS01\t\t12.50\t100\t7\t1\t备注A',
      'C02\t\t\t9\t\t\t\t备注B',
      'X99\t\t\t\t\t\t\t',
    ].join('\n');
    const res = proc.pasteText(text);

    expect(res.filled).toBe(2);
    expect(res.appended).toBe(1);
    expect(res.unknownColors).toEqual(['X99']);

    const r0 = proc.rows.find(r => r.color_no === 'C01')!;
    expect(r0.product_color_id).toBe(11);
    expect(r0.supplier_product_color_id).toBe(31);
    expect(r0.supplier_color_name).toBe('大红');
    expect(r0.supplier_price).toBe('12.50');
    expect(r0.min_order_quantity).toBe('100');
    expect(r0.lead_time).toBe('7');
    expect(r0.priority).toBe('1');
    expect(r0.remarks).toBe('备注A');

    const r1 = proc.rows.find(r => r.color_no === 'C02')!;
    expect(r1.product_color_id).toBe(12);
    expect(r1.supplier_product_color_id).toBeNull();
    expect(r1.supplier_price).toBe('9');
    expect(r1.remarks).toBe('备注B');

    const r2 = proc.rows.find(r => r.color_no === 'X99')!;
    expect(r2.product_color_id).toBeNull();
  });

  it('粘贴色号与已有行一致时覆盖该行而不是新增重复行', async () => {
    await boot();
    const res = proc.pasteText('C01\tS01\t\t5\t');
    expect(res.filled).toBe(1);
    expect(res.appended).toBe(0);
    expect(proc.rows.length).toBe(2);
    expect(proc.rows[0].supplier_price).toBe('5');
  });
});

describe('供应商颜色名称联动', () => {
  it('选中供应商色号后颜色名称自动带出', async () => {
    await boot();
    proc.applyRowSupplierColor(proc.rows[0], 31);
    expect(proc.rows[0].supplier_color_no).toBe('S01');
    expect(proc.rows[0].supplier_color_name).toBe('大红');
  });

  it('清空供应商色号后编号与名称一并清空', async () => {
    await boot();
    proc.applyRowSupplierColor(proc.rows[0], 31);
    proc.applyRowSupplierColor(proc.rows[0], null);
    expect(proc.rows[0].supplier_color_no).toBe('');
    expect(proc.rows[0].supplier_color_name).toBe('');
  });

  it('换供应商商品后各行色号与名称失效清空', async () => {
    await boot();
    proc.applyRowSupplierColor(proc.rows[0], 31);
    await proc.handleHeadSupplierChange(2);
    expect(proc.rows[0].supplier_product_color_id).toBeNull();
    expect(proc.rows[0].supplier_color_no).toBe('');
    expect(proc.rows[0].supplier_color_name).toBe('');
  });
});

describe('备注随请求体上送', () => {
  it('提交时 remarks 按 trim 后空串转 null 口径上送', async () => {
    await boot();
    proc.rows[0].remarks = '  加急备注  ';
    proc.rows[1].remarks = '';
    mockBatchCreate.mockResolvedValue({
      data: { total_count: 2, created_count: 2, failed_count: 0, errors: [] },
    } as never);

    await proc.submit();

    const items = vi.mocked(batchCreateSkuMappings).mock.calls[0]![0].items;
    expect(items[0].remarks).toBe('加急备注');
    expect(items[1].remarks).toBeNull();
    // 成功条数提示在 lastSummary 上就地显示
    expect(proc.lastSummary.value?.ok).toBe(true);
    expect(proc.lastSummary.value?.text).toContain('2');
  });
});
