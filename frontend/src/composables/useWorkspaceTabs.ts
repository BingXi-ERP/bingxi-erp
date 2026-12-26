import { computed, ref, watch } from 'vue';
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

  // 页签高亮键：本地 ref 与解析后的 activeTab 双向同步。
  // 用 ref 而非纯 computed：点击页签时先立即写入本地值让 el-tabs 高亮同步落位，
  // 再走路由跳转；路由解析结果变化（深链/权限变化）时由 watch 回写，避免高亮与内容错位。
  const activeTabKey = ref('');
  watch(
    activeTab,
    tab => {
      if (tab) activeTabKey.value = tab.key;
    },
    { immediate: true }
  );

  function selectTab(key: string): void {
    const tab = visibleTabs.value.find(item => item.key === key);
    if (!tab) return;
    if (route.query.workspace_tab === tab.key) return;
    // 先同步高亮再跳转：路由更新是异步的，提前落位可消除点击后高亮滞后于内容的窗口
    activeTabKey.value = key;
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
