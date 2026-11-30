import { flushPromises, shallowMount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { LocationQuery } from 'vue-router';
import PurchaseReturnPage from '@/views/purchase-return/index.vue';

vi.unmock('vue-router');

const { prepareFromInspection, messageError, initLoad, formData } = vi.hoisted(() => ({
  prepareFromInspection: vi.fn(),
  messageError: vi.fn(),
  initLoad: vi.fn(),
  formData: { items: [] as Array<{ inspectionId: number }> },
}));

vi.mock('vue-i18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

vi.mock('element-plus', () => ({
  ElMessage: { error: messageError },
}));

vi.mock('@/utils/logger', () => ({
  logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() },
}));

vi.mock('@element-plus/icons-vue', () => ({ Plus: { template: '<span />' } }));

vi.mock('@/views/purchase-return/composables/usePrRtn', () => ({
  usePrRtn: () => ({
    stats: {},
    queryParams: {},
    formData,
    initLoad,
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
  default: { name: 'PurchaseReturnForm', props: ['visible'], template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnDetail.vue', () => ({
  default: { template: '<div />' },
}));
vi.mock('@/views/purchase-return/components/PurchaseReturnApproval.vue', () => ({
  default: { template: '<div />' },
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(resolvePromise => {
    resolve = resolvePromise;
  });
  return { promise, resolve };
}

let initialQuery: LocationQuery;

async function mountPage() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/purchase', component: PurchaseReturnPage }],
  });
  await router.push({ path: '/purchase', query: initialQuery, hash: '#items' });
  await router.isReady();
  const replace = vi.spyOn(router, 'replace');
  const wrapper = shallowMount(PurchaseReturnPage, {
    global: {
      plugins: [router],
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
  return { router, replace, wrapper };
}

function isFormVisible(wrapper: Awaited<ReturnType<typeof mountPage>>['wrapper']) {
  return wrapper.findComponent({ name: 'PurchaseReturnForm' }).props('visible');
}

describe('采购退货质检预填导航', () => {
  beforeEach(() => {
    initialQuery = {};
    prepareFromInspection.mockReset();
    prepareFromInspection.mockResolvedValue(true);
    messageError.mockReset();
    initLoad.mockReset();
    formData.items = [];
  });

  it('预填成功后才清理触发参数并打开表单，保留其他 query 与锚点', async () => {
    const request = deferred<boolean>();
    prepareFromInspection.mockReturnValue(request.promise);
    initialQuery = { workspace_tab: 'returns', fromInspection: '17', source: 'quality' };
    const { router, replace, wrapper } = await mountPage();

    expect(prepareFromInspection).toHaveBeenCalledWith(17);
    expect(replace).not.toHaveBeenCalled();
    expect(isFormVisible(wrapper)).toBe(false);

    request.resolve(true);
    await flushPromises();

    expect(replace).toHaveBeenCalledWith({
      path: '/purchase',
      query: { workspace_tab: 'returns', source: 'quality' },
      hash: '#items',
    });
    expect(router.currentRoute.value.query).toEqual({
      workspace_tab: 'returns',
      source: 'quality',
    });
    expect(router.currentRoute.value.hash).toBe('#items');
    expect(isFormVisible(wrapper)).toBe(true);
  });

  it('组件挂载后到达的 fromInspection 仍会发起预填', async () => {
    const { router, wrapper } = await mountPage();
    expect(prepareFromInspection).not.toHaveBeenCalled();

    await router.push({ query: { workspace_tab: 'returns', fromInspection: '18' } });
    await flushPromises();

    expect(prepareFromInspection).toHaveBeenCalledExactlyOnceWith(18);
    expect(router.currentRoute.value.query.fromInspection).toBeUndefined();
    expect(isFormVisible(wrapper)).toBe(true);
  });

  it('预填失败保留触发参数与明确提示，移除后重新到达可重试', async () => {
    prepareFromInspection.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    initialQuery = { workspace_tab: 'returns', fromInspection: '17' };
    const { router, replace, wrapper } = await mountPage();

    expect(messageError).toHaveBeenCalledWith('purchaseReturn.message.inspectionLoadFailed');
    expect(replace).not.toHaveBeenCalled();
    expect(router.currentRoute.value.query.fromInspection).toBe('17');
    expect(isFormVisible(wrapper)).toBe(false);

    await router.push({ query: { workspace_tab: 'returns' } });
    await router.push({ query: { workspace_tab: 'returns', fromInspection: '17' } });
    await flushPromises();

    expect(prepareFromInspection).toHaveBeenCalledTimes(2);
    expect(router.currentRoute.value.query.fromInspection).toBeUndefined();
    expect(isFormVisible(wrapper)).toBe(true);
  });

  it('预填请求抛错时保留触发参数且不吞错', async () => {
    prepareFromInspection.mockRejectedValue(new Error('inspection request failed'));
    initialQuery = { workspace_tab: 'returns', fromInspection: '17' };
    const { router, replace, wrapper } = await mountPage();

    expect(messageError).toHaveBeenCalledWith('purchaseReturn.message.inspectionLoadFailed');
    expect(replace).not.toHaveBeenCalled();
    expect(router.currentRoute.value.query.fromInspection).toBe('17');
    expect(isFormVisible(wrapper)).toBe(false);
  });

  it('同一 id 的在途触发与已成功触发均去重', async () => {
    const request = deferred<boolean>();
    prepareFromInspection.mockReturnValue(request.promise);
    initialQuery = { fromInspection: '17' };
    const { router, wrapper } = await mountPage();

    await router.push({ query: {} });
    await router.push({ query: { fromInspection: '17' } });
    await flushPromises();
    expect(prepareFromInspection).toHaveBeenCalledTimes(1);

    request.resolve(true);
    await flushPromises();
    await router.push({ query: {} });
    await router.push({ query: { fromInspection: '17' } });
    await flushPromises();

    expect(prepareFromInspection).toHaveBeenCalledTimes(1);
    expect(isFormVisible(wrapper)).toBe(true);
  });

  it('快速切换到新 id 时串行预填，旧结果不打开或清理新触发', async () => {
    const oldRequest = deferred<boolean>();
    const newRequest = deferred<boolean>();
    prepareFromInspection.mockImplementation((inspectionId: number) => {
      if (inspectionId === 17) return oldRequest.promise;
      formData.items = [{ inspectionId }];
      return newRequest.promise;
    });
    initialQuery = { workspace_tab: 'returns', fromInspection: '17' };
    const { router, replace, wrapper } = await mountPage();

    await router.push({ query: { workspace_tab: 'returns', fromInspection: '18' } });
    await flushPromises();
    expect(prepareFromInspection).toHaveBeenCalledExactlyOnceWith(17);

    oldRequest.resolve(true);
    await flushPromises();
    expect(prepareFromInspection).toHaveBeenNthCalledWith(2, 18);
    expect(replace).not.toHaveBeenCalled();
    expect(router.currentRoute.value.query.fromInspection).toBe('18');
    expect(isFormVisible(wrapper)).toBe(false);

    newRequest.resolve(true);
    await flushPromises();
    expect(formData.items).toEqual([{ inspectionId: 18 }]);
    expect(router.currentRoute.value.query.fromInspection).toBeUndefined();
    expect(isFormVisible(wrapper)).toBe(true);
  });

  it('在途请求完成前已离开的排队 id 不再发起预填', async () => {
    const oldRequest = deferred<boolean>();
    prepareFromInspection.mockReturnValue(oldRequest.promise);
    initialQuery = { fromInspection: '17' };
    const { router, replace, wrapper } = await mountPage();

    await router.push({ query: { fromInspection: '18' } });
    await router.push({ query: { workspace_tab: 'returns' } });
    oldRequest.resolve(true);
    await flushPromises();

    expect(prepareFromInspection).toHaveBeenCalledExactlyOnceWith(17);
    expect(replace).not.toHaveBeenCalled();
    expect(isFormVisible(wrapper)).toBe(false);
  });
});
