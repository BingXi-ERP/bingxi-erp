import { flushPromises, mount } from '@vue/test-utils';
import { ElTable, ElTableColumn } from 'element-plus';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import BatchAdjust from '@/views/color-prices/batch-adjust.vue';
import { getColorPriceList } from '@/api/color-price';
import type { ColorPriceListItem } from '@/api/color-price';

vi.mock('vue-router', async importOriginal => ({
  ...(await importOriginal()),
  useRoute: () => ({ query: { ids: '1' } }),
  useRouter: () => ({ back: vi.fn(), replace: vi.fn() }),
}));

vi.mock('@/api/color-price', () => ({
  getColorPriceList: vi.fn(),
  batchAdjustColorPrices: vi.fn(),
  calculateColorPrice: vi.fn(),
  formatPrice: (value: string) => `¥${value}`,
  getLevelColor: () => 'primary',
}));

const price: ColorPriceListItem = {
  id: 1,
  product_id: 1,
  color_id: 1,
  currency: 'CNY',
  base_price: '15.00',
  effective_from: '2026-11-29',
  effective_to: null,
  customer_level: null,
  min_quantity: null,
  max_quantity: null,
  customer_id: null,
  season: null,
  is_active: true,
  priority: 0,
  approval_status: 'APPROVED',
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
};

let host: HTMLDivElement | undefined;
let wrapper: ReturnType<typeof mount> | undefined;

beforeEach(() => {
  vi.mocked(getColorPriceList).mockResolvedValue({
    code: 200,
    message: 'success',
    data: { items: [price], total: 1, page: 1, page_size: 50 },
  });
  host = document.createElement('div');
  document.body.appendChild(host);
});

afterEach(() => {
  wrapper?.unmount();
  host?.remove();
  wrapper = undefined;
  host = undefined;
});

describe('批量调价旧深链选择恢复', () => {
  it('表格内部选择、全选态与行复选框保持同一价格 ID', async () => {
    wrapper = mount(BatchAdjust, {
      attachTo: host,
      global: {
        components: { ElTable, ElTableColumn },
        stubs: {
          ElPageHeader: true,
          ElRow: { template: '<div><slot /></div>' },
          ElCol: { template: '<div><slot /></div>' },
          ElCard: { template: '<section><slot name="header" /><slot /></section>' },
          ElForm: { template: '<form><slot /></form>' },
          ElFormItem: { template: '<div><slot /></div>' },
          ElInput: true,
          ElSelect: true,
          ElOption: true,
          ElButton: true,
          ElTag: { template: '<span><slot /></span>' },
          ElRadioGroup: true,
          ElRadio: true,
          ElRadioButton: true,
          ElDivider: true,
          ElAlert: true,
        },
        directives: { loading: {} },
      },
    });

    await flushPromises();
    await flushPromises();

    const table = wrapper.findComponent({ name: 'ElTable' });
    const exposed = table.vm.$.exposed;
    expect(table.exists()).toBe(true);
    expect(exposed.getSelectionRows().map((row: ColorPriceListItem) => row.id)).toEqual([1]);
    expect(exposed.store.states.isAllSelected.value).toBe(true);

    const row = wrapper.get('.batch-adjust .el-table__row');
    expect(row.get('input[type="checkbox"]').element).toHaveProperty('checked', true);
    expect(table.get('thead input[type="checkbox"]').element).toHaveProperty('checked', true);
    expect(wrapper.text()).toContain('共 1 条');
  });
});
