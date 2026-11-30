import { flushPromises, mount } from '@vue/test-utils';
import { defineComponent, h, type PropType } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import BatchAdjust from '@/views/color-prices/batch-adjust.vue';
import { getColorPriceList } from '@/api/color-price';

vi.mock('@/composables/useBreakpoint', () => ({
  useBreakpoint: () => ({ width: { value: 1200 } }),
}));

vi.mock('@/api/color-price', () => ({
  getColorPriceList: vi.fn(),
  batchAdjustColorPrices: vi.fn(),
  calculateColorPrice: vi.fn(),
  formatPrice: (value: string) => value,
  getLevelColor: () => 'primary',
}));

const price = {
  id: 1,
  product_id: 1,
  color_id: 1,
  currency: 'CNY',
  base_price: '15.000000',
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
  created_at: '2026-11-29T12:24:58.873101Z',
  updated_at: '2026-11-29T12:24:58.873101Z',
};

const ContainerStub = { template: '<div><slot /></div>' };

const ElTableStub = defineComponent({
  name: 'ElTable',
  props: {
    data: { type: Array as PropType<Array<{ id: number }>>, default: () => [] },
  },
  setup(props, { expose }) {
    expose({
      clearSelection: vi.fn(),
      toggleRowSelection: vi.fn(),
    });
    return () =>
      h('div', {
        class: 'el-table',
        'data-testid': 'price-table',
        'data-ids': (props.data ?? []).map((row: { id: number }) => row.id).join(','),
      });
  },
});

describe('色价批量调价列表响应契约', () => {
  beforeEach(() => {
    vi.mocked(getColorPriceList).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { items: [price], total: 1, page: 1, page_size: 50 },
    });
  });

  it('从 ApiResponse.data.items 渲染真实价格行', async () => {
    const wrapper = mount(BatchAdjust, {
      global: {
        directives: { loading: {} },
        stubs: {
          ElPageHeader: true,
          ElRow: ContainerStub,
          ElCol: ContainerStub,
          ElCard: ContainerStub,
          ElForm: true,
          ElFormItem: true,
          ElInput: true,
          ElSelect: true,
          ElOption: true,
          ElButton: true,
          ElTable: ElTableStub,
          ElTableColumn: true,
          ElTag: true,
          ElRadioGroup: true,
          ElRadioButton: true,
          ElDivider: true,
          ElAlert: true,
        },
      },
    });

    await flushPromises();

    expect(wrapper.get('[data-testid="price-table"]').attributes('data-ids')).toBe('1');
  });
});
