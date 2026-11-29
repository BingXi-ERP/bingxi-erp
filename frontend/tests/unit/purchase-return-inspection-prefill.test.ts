import { enableAutoUnmount, flushPromises, shallowMount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { LocationQuery } from 'vue-router';
import PurchaseReturnPage from '@/views/purchase-return/index.vue';
import type { PurchaseInspection, PurchaseInspectionItemRecord } from '@/api/purchase-inspection';

vi.unmock('vue-router');

const { requestGet, messageError, loggerError } = vi.hoisted(() => ({
  requestGet: vi.fn(),
  messageError: vi.fn(),
  loggerError: vi.fn(),
}));

vi.mock('@/api/request', () => ({
  request: {
    get: (...args: unknown[]) => requestGet(...args),
    post: vi.fn(),
    put: vi.fn(),
    delete: vi.fn(),
  },
}));

vi.mock('element-plus', () => ({
  ElMessage: { error: messageError },
}));

vi.mock('@/utils/logger', () => ({
  logger: { error: loggerError, warn: vi.fn(), info: vi.fn() },
  logAuxLoadFailure: vi.fn(),
}));

vi.mock('@element-plus/icons-vue', () => ({ Plus: { template: '<span />' } }));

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
  default: {
    name: 'PurchaseReturnForm',
    props: ['visible', 'formData', 'isEdit'],
    template: '<div />',
  },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnDetail.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnApproval.vue', () => ({
  default: { template: '<div />' },
}));

enableAutoUnmount(afterEach);

const inspection: PurchaseInspection = {
  id: 17,
  inspection_no: 'PI-20261129-0017',
  receipt_id: 41,
  order_id: 42,
  supplier_id: 7,
  inspection_date: '2026-11-29',
  inspector_id: 3,
  inspection_type: 'fabric',
  sample_size: 10,
  defect_count: 0,
  pass_quantity: 10,
  reject_quantity: 0,
  inspection_status: 'completed',
  inspection_result: '合格',
  quality_score: 100,
  defect_description: null,
  attachment_urls: null,
  notes: null,
  created_at: '2026-11-29T08:00:00Z',
  updated_at: '2026-11-29T08:30:00Z',
  completed_at: '2026-11-29T08:30:00Z',
  completed_by: 3,
};

const qualifiedItem: PurchaseInspectionItemRecord = {
  id: 101,
  inspection_id: 17,
  product_id: 88,
  item_name: '全棉坯布',
  qualified_quantity: '10.0000',
  unqualified_quantity: '0.0000',
  remark: null,
};

const defectiveItem: PurchaseInspectionItemRecord = {
  id: 102,
  inspection_id: 17,
  product_id: 89,
  item_name: '全棉成品布',
  qualified_quantity: '7.5000',
  unqualified_quantity: '2.5000',
  remark: '色差',
};

let inspectionItems: PurchaseInspectionItemRecord[];

async function mountPage(query: LocationQuery) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/purchase', component: PurchaseReturnPage }],
  });
  await router.push({ path: '/purchase', query, hash: '#items' });
  await router.isReady();
  const replace = vi.spyOn(router, 'replace');
  const wrapper = shallowMount(PurchaseReturnPage, {
    global: {
      plugins: [router],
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
  return { router, replace, wrapper };
}

function formVisible(wrapper: Awaited<ReturnType<typeof mountPage>>['wrapper']) {
  return wrapper.findComponent({ name: 'PurchaseReturnForm' }).props('visible');
}

describe('采购退货质检预填真实 composable 回归', () => {
  beforeEach(() => {
    inspectionItems = [];
    requestGet.mockReset();
    requestGet.mockImplementation((url: string) => {
      if (url === '/purchase/inspections/17') {
        return Promise.resolve({ data: inspection });
      }
      if (url === '/purchase/inspections/17/items') {
        return Promise.resolve({
          data: {
            items: inspectionItems,
            total: inspectionItems.length,
            inspection_id: 17,
          },
        });
      }
      if (
        url === '/purchase/returns' ||
        url === '/purchase/suppliers' ||
        url === '/purchase/orders' ||
        url === '/products' ||
        url === '/warehouses'
      ) {
        return Promise.resolve({ data: { items: [], total: 0 } });
      }
      throw new Error(`未预期的 GET 请求: ${url}`);
    });
    messageError.mockReset();
    loggerError.mockReset();
  });

  it.each([
    { name: '空明细', items: [] },
    { name: '全部合格', items: [qualifiedItem] },
  ])('$name 时保留 query，源单补齐后可重新到达并预填', async ({ items }) => {
    inspectionItems = items;
    const { router, replace, wrapper } = await mountPage({
      workspace_tab: 'returns',
      fromInspection: '17',
    });

    expect(router.currentRoute.value.query).toEqual({
      workspace_tab: 'returns',
      fromInspection: '17',
    });
    expect(replace).not.toHaveBeenCalled();
    expect(formVisible(wrapper)).toBe(false);
    expect(messageError).toHaveBeenCalledTimes(1);

    await router.push({ query: { workspace_tab: 'returns' } });
    inspectionItems = [defectiveItem];
    await router.push({ query: { workspace_tab: 'returns', fromInspection: '17' } });
    await flushPromises();

    expect(router.currentRoute.value.query).toEqual({ workspace_tab: 'returns' });
    expect(formVisible(wrapper)).toBe(true);
    expect(wrapper.findComponent({ name: 'PurchaseReturnForm' }).props('formData')).toMatchObject({
      purchaseOrderId: 42,
      receiptId: 41,
      supplierId: 7,
      reasonType: '品质瑕疵',
      items: [{ productId: 89, quantity: 2.5, unitPrice: 0, reason: '色差' }],
    });
    expect(messageError).toHaveBeenCalledTimes(1);
  });
});
