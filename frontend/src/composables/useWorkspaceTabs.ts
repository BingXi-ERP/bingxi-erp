import { computed, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { hasRoutePermission } from '@/utils/permissions';
import { useUserStore } from '@/store/user';
import { WORKSPACES, resolveWorkspaceTab } from '@/config/workspaces';
import type { WorkspaceTabDefinition } from '@/config/workspaces';

export function useWorkspaceTabs() {
  const route = useRoute();
  const router = useRouter();
  const userStore = useUserStore();
  const workspace = computed(
    () => WORKSPACES[route.matched[route.matched.length - 1]?.path ?? route.path]
  );
  const permissions = computed<readonly string[]>(() => userStore.userInfo?.permissions ?? []);
  const canAccess = (required: string | string[]) =>
    hasRoutePermission(required, permissions.value);
  const visibleTabs = computed<WorkspaceTabDefinition[]>(() =>
    workspace.value ? workspace.value.tabs.filter(tab => canAccess(tab.permissions)) : []
  );
  const activeTab = computed(() =>
    workspace.value
      ? resolveWorkspaceTab(workspace.value, route.query.workspace_tab, canAccess)
      : undefined
  );

  const activeTabKey = computed({
    get: () => activeTab.value?.key ?? '',
    set: (key: string) => selectTab(key),
  });

  function selectTab(key: string): void {
    const tab = visibleTabs.value.find(item => item.key === key);
    if (!tab) return;
    if (route.query.workspace_tab === tab.key) return;
    void router.replace({
      path: route.path,
      query: { ...route.query, workspace_tab: tab.key },
    });
  }

  watch(
    () => [route.path, route.query.workspace_tab, permissions.value] as const,
    () => {
      if (activeTab.value && route.query.workspace_tab !== activeTab.value.key) {
        selectTab(activeTab.value.key);
      }
    },
    { immediate: true }
  );

  return { workspace, visibleTabs, activeTab, activeTabKey, selectTab };
}
