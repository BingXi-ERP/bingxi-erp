import { flushPromises, shallowMount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import PurchaseReturnPage from '@/views/purchase-return/index.vue';

const { replace, prepareFromInspection } = vi.hoisted(() => ({
  replace: vi.fn(),
  prepareFromInspection: vi.fn(),
}));

vi.mock('vue-router', () => ({
  useRoute: () => ({
    path: '/purchase',
    query: { workspace_tab: 'returns', fromInspection: '17' },
    hash: '#items',
  }),
  useRouter: () => ({ replace }),
}));

vi.mock('vue-i18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

vi.mock('element-plus', () => ({
  ElMessage: { error: vi.fn() },
}));

vi.mock('@element-plus/icons-vue', () => ({ Plus: { template: '<span />' } }));

vi.mock('@/views/purchase-return/composables/usePrRtn', () => ({
  usePrRtn: () => ({
    stats: {},
    queryParams: {},
    formData: { items: [] },
    initLoad: vi.fn(),
    prepareFromInspection,
  }),
}));

vi.mock('@/views/purchase-return/composables/usePrRtnProc', () => ({
  usePrRtnProc: () => ({
    approveDialogVisible: false,
    handleSubmit: vi.fn(),
    openApprove: vi.fn(),
    handleDelete: vi.fn(),
    handleApproveConfirm: vi.fn(),
    handleReject: vi.fn(),
  }),
}));

vi.mock('@/views/purchase-return/components/PurchaseReturnFilter.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnTable.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnForm.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnDetail.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnApproval.vue', () => ({
  default: { template: '<div />' },
}));

describe('采购退货质检预填导航', () => {
  beforeEach(() => {
    replace.mockReset();
    prepareFromInspection.mockReset();
    prepareFromInspection.mockResolvedValue(true);
  });

  it('清除触发参数时保留当前工作台路径、页签与锚点', async () => {
    shallowMount(PurchaseReturnPage, {
      global: {
        directives: { permission: () => undefined },
        stubs: {
          ElIcon: true,
          ElButton: true,
          ElCard: true,
          ElCol: true,
          ElRow: true,
        },
      },
    });
    await flushPromises();

    expect(prepareFromInspection).toHaveBeenCalledWith(17);
    expect(replace).toHaveBeenCalledWith({
      path: '/purchase',
      query: { workspace_tab: 'returns' },
      hash: '#items',
    });
  });
});
