import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { createMemoryHistory, createRouter } from 'vue-router';
import { defineComponent, h } from 'vue';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useWorkspaceTabs } from '@/composables/useWorkspaceTabs';
import { useUserStore } from '@/store/user';
import type { UserInfo } from '@/types/api';

vi.unmock('vue-router');
vi.unmock('pinia');

const Harness = defineComponent({
  setup() {
    const { activeTab, selectTab, visibleTabs } = useWorkspaceTabs();
    return () =>
      h('div', [
        h('span', { 'data-testid': 'active' }, activeTab.value?.key ?? 'forbidden'),
        h('span', { 'data-testid': 'tabs' }, visibleTabs.value.map(tab => tab.key).join(',')),
        h('button', { 'data-testid': 'select-360', onClick: () => selectTab('360') }, '360'),
      ]);
  },
});

async function createHarness(initialPath: string, permissions: string[]) {
  const pinia = createPinia();
  setActivePinia(pinia);
  const store = useUserStore();
  store.setUserInfo({ id: 1, username: 'tester', permissions } as UserInfo);
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/supplier', component: Harness }],
  });
  await router.push(initialPath);
  await router.isReady();
  const wrapper = mount(Harness, { global: { plugins: [pinia, router] } });
  await flushPromises();
  return { router, store, wrapper };
}

describe('工作台 URL 与权限同步', () => {
  beforeEach(() => localStorage.clear());

  it('有效深链在刷新后保持当前 Tab', async () => {
    const { router, wrapper } = await createHarness('/supplier?workspace_tab=evaluation', [
      'suppliers:read',
    ]);
    expect(wrapper.get('[data-testid="active"]').text()).toBe('evaluation');
    expect(router.currentRoute.value.query.workspace_tab).toBe('evaluation');
  });

  it('尾斜杠深链仍解析为同一工作台', async () => {
    const { router, wrapper } = await createHarness('/supplier/?workspace_tab=evaluation', [
      'suppliers:read',
    ]);
    expect(wrapper.get('[data-testid="active"]').text()).toBe('evaluation');
    expect(router.currentRoute.value.path).toBe('/supplier/');
    expect(router.currentRoute.value.query.workspace_tab).toBe('evaluation');
  });

  it('内层 tab 查询参数不参与外层页签解析且不被改写', async () => {
    const { router, wrapper } = await createHarness('/supplier?tab=quality', ['suppliers:read']);
    expect(wrapper.get('[data-testid="active"]').text()).toBe('profile');
    expect(router.currentRoute.value.query.tab).toBe('quality');
    expect(router.currentRoute.value.query.workspace_tab).toBe('profile');
  });

  it('非法深链回落到首个有权 Tab 并重写 URL', async () => {
    const { router, wrapper } = await createHarness('/supplier?workspace_tab=missing', [
      'suppliers:read',
    ]);
    expect(wrapper.get('[data-testid="active"]').text()).toBe('profile');
    expect(router.currentRoute.value.query.workspace_tab).toBe('profile');
  });

  it('无权限时不渲染任何 Tab', async () => {
    const { wrapper } = await createHarness('/supplier?workspace_tab=evaluation', []);
    expect(wrapper.get('[data-testid="active"]').text()).toBe('forbidden');
    expect(wrapper.get('[data-testid="tabs"]').text()).toBe('');
  });

  it('切换 Tab 会更新 URL 且保留内层与其他查询参数', async () => {
    const { router, wrapper } = await createHarness('/supplier?from=dashboard&tab=quality', [
      'suppliers:read',
    ]);
    await wrapper.get('[data-testid="select-360"]').trigger('click');
    await flushPromises();
    expect(router.currentRoute.value.fullPath).toBe(
      '/supplier?from=dashboard&tab=quality&workspace_tab=360'
    );
    expect(wrapper.get('[data-testid="active"]').text()).toBe('360');
  });
});
