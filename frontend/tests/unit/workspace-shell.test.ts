import { mount } from '@vue/test-utils';
import { h } from 'vue';
import { describe, expect, it, vi } from 'vitest';
import WorkspaceShell from '@/components/WorkspaceShell.vue';

vi.mock('vue-i18n', () => ({
  useI18n: () => ({ t: (key: string) => key }),
}));

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: vi.fn() }),
}));

vi.mock('@/composables/useWorkspaceTabs', () => ({
  useWorkspaceTabs: () => ({
    workspace: { value: { titleKey: 'layout.menu.supplier' } },
    visibleTabs: {
      value: [
        { key: 'profile', labelKey: 'layout.menu.supplier', component: { render: () => h('div') } },
        {
          key: 'evaluation',
          labelKey: 'layout.menu.supplierEvaluation',
          component: { render: () => h('div') },
        },
      ],
    },
    activeTab: { value: { key: 'profile' } },
    activeTabKey: { value: 'profile' },
  }),
}));

describe('工作台外壳', () => {
  it('启用 Element Plus 页签懒挂载，避免进入工作台时加载全部有权页面', () => {
    const wrapper = mount(WorkspaceShell, {
      global: {
        stubs: {
          ElTabs: { name: 'ElTabs', props: { lazy: Boolean }, template: '<div><slot /></div>' },
          ElTabPane: { template: '<div><slot /></div>' },
          ElResult: { template: '<div />' },
          ElButton: { template: '<button />' },
        },
      },
    });
    expect(wrapper.findComponent({ name: 'ElTabs' }).props('lazy')).toBe(true);
  });
});
