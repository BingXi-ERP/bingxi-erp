import { flushPromises, mount } from '@vue/test-utils';
import { defineComponent, h, type PropType } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ColorPriceDetail from '@/views/color-prices/detail.vue';
import SeasonalRulesTab from '@/views/color-prices/tabs/SeasonalRulesTab.vue';
import CustomerSpecialTab from '@/views/color-prices/tabs/CustomerSpecialTab.vue';
import {
  getColorPrice,
  getColorPriceHistory,
  getCustomerSpecialPriceList,
  getSeasonalRuleList,
  getTierList,
} from '@/api/color-price';

vi.mock('@/composables/useBreakpoint', () => ({
  useBreakpoint: () => ({ width: { value: 1200 } }),
}));

vi.mock('vue-router', async importOriginal => ({
  ...(await importOriginal()),
  useRoute: () => ({ params: { id: '1' } }),
}));

vi.mock('@/api/color-price', () => ({
  getColorPrice: vi.fn(),
  getColorPriceHistory: vi.fn(),
  getTierList: vi.fn(),
  createTier: vi.fn(),
  deleteTier: vi.fn(),
  updateColorPrice: vi.fn(),
  approveColorPrice: vi.fn(),
  getSeasonalRuleList: vi.fn(),
  createSeasonalRule: vi.fn(),
  getSeasonalRule: vi.fn(),
  updateSeasonalRule: vi.fn(),
  deleteSeasonalRule: vi.fn(),
  getCustomerSpecialPriceList: vi.fn(),
  createCustomerSpecialPrice: vi.fn(),
  formatPrice: (value: string) => `price:${value}`,
  getLevelColor: () => 'primary',
  getSeasonColor: () => 'success',
  getApprovalColor: () => 'success',
}));

const ContainerStub = { template: '<div><slot /></div>' };

const ElTableStub = defineComponent({
  name: 'ElTable',
  props: {
    data: { type: Array as PropType<Array<{ id: number }>>, default: () => [] },
  },
  setup(props) {
    return () =>
      h('div', {
        class: 'el-table',
        'data-testid': 'table',
        'data-ids': props.data.map((row: { id: number }) => row.id).join(','),
      });
  },
});

const commonStubs = {
  ElPageHeader: true,
  ElRow: ContainerStub,
  ElCol: ContainerStub,
  ElCard: ContainerStub,
  ElDescriptions: ContainerStub,
  ElDescriptionsItem: ContainerStub,
  ElButton: true,
  ElTag: true,
  ElEmpty: true,
  ElTable: ElTableStub,
  ElTableColumn: true,
  ElDialog: true,
  ElForm: true,
  ElFormItem: true,
  ElInput: true,
  ElSelect: true,
  ElOption: true,
  ElRadioGroup: true,
  ElRadio: true,
  ElSwitch: true,
  PriceHistoryChart: true,
};

const price = {
  id: 1,
  product_id: 2,
  color_id: 3,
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
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
  notes: null,
  created_by: null,
  approved_by: null,
  approved_at: null,
};

const tier = {
  id: 7,
  product_color_price_id: 1,
  min_quantity: '1',
  max_quantity: null,
  tier_price: '14.000000',
  customer_level: null,
  sequence: 1,
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
};

const seasonalRule = {
  id: 11,
  rule_name: '春夏调价',
  season: 'SS',
  product_category_id: null,
  adjustment_type: 'percentage',
  adjustment_value: '5.00',
  valid_from: '2026-11-29',
  valid_until: null,
  is_active: true,
  description: null,
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
};

const customerSpecialPrice = {
  id: 13,
  customer_id: 5,
  product_id: 2,
  color_id: 3,
  special_price: '12.500000',
  discount_percent: null,
  currency: 'CNY',
  valid_from: '2026-11-29',
  valid_until: null,
  notes: null,
  approved_by: null,
  approved_at: null,
  created_at: '2026-11-29T00:00:00Z',
  updated_at: '2026-11-29T00:00:00Z',
};

describe('色价工作台 ApiResponse 契约', () => {
  beforeEach(() => {
    vi.mocked(getColorPrice).mockResolvedValue({ code: 200, message: 'success', data: price });
    vi.mocked(getColorPriceHistory).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { items: [], total: 0, page: 1, page_size: 100 },
    });
    vi.mocked(getTierList).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { items: [tier], total: 1 },
    });
    vi.mocked(getSeasonalRuleList).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { items: [seasonalRule], total: 1, page: 1, page_size: 20 },
    });
    vi.mocked(getCustomerSpecialPriceList).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { items: [customerSpecialPrice], total: 1 },
    });
  });

  it('详情页从 ApiResponse.data 渲染价格与阶梯价', async () => {
    const wrapper = mount(ColorPriceDetail, {
      global: { directives: { loading: {} }, stubs: commonStubs },
    });

    await flushPromises();

    expect(wrapper.text()).toContain('price:15.000000');
    expect(wrapper.get('[data-testid="table"]').attributes('data-ids')).toBe('7');
  });

  it('季节规则从 ApiResponse.data.items 渲染真实行', async () => {
    const wrapper = mount(SeasonalRulesTab, {
      global: { directives: { loading: {} }, stubs: commonStubs },
    });

    await flushPromises();

    expect(wrapper.get('[data-testid="table"]').attributes('data-ids')).toBe('11');
  });

  it('客户专属价从 ApiResponse.data.items 渲染真实行', async () => {
    const wrapper = mount(CustomerSpecialTab, {
      global: { directives: { loading: {} }, stubs: commonStubs },
    });

    await flushPromises();

    expect(wrapper.get('[data-testid="table"]').attributes('data-ids')).toBe('13');
  });
});
