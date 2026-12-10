<!--
  PortalLayout.vue - 客户门户布局
  面向 role.code = customer 的外部账号，与员工端 MainLayout 完全分离：
  门户读面由后端 is_customer_portal_read_path 精确豁免 RBAC，行级归属由账号绑定的
  customer_id 决定，因此这里不渲染员工菜单树、不做权限码判定，只做路由准入与导航。
-->
<template>
  <div class="portal-layout">
    <header class="portal-header">
      <div class="portal-brand">
        <span class="portal-brand__title">{{ t('portal.layout.brand') }}</span>
        <span class="portal-brand__subtitle">{{ t('portal.layout.subtitle') }}</span>
      </div>
      <div class="portal-user">
        <span class="portal-user__name">{{ displayName }}</span>
        <el-button link type="primary" @click="handleLogout">
          {{ t('portal.layout.logout') }}
        </el-button>
      </div>
    </header>

    <nav class="portal-nav">
      <el-menu :default-active="activeNav" mode="horizontal" router :ellipsis="false">
        <el-menu-item
          v-for="item in navItems"
          :key="item.path"
          :index="item.path"
          :route="item.path"
        >
          {{ t(item.labelKey) }}
        </el-menu-item>
      </el-menu>
    </nav>

    <main class="portal-main">
      <router-view />
    </main>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { useUserStore } from '@/store/user';

const { t } = useI18n({ useScope: 'global' });
const route = useRoute();
const router = useRouter();
const userStore = useUserStore();

// 路径即 el-menu 的 index，default-active 取当前门户子路由，保证刷新后导航仍高亮。
const navItems = [
  { path: '/portal', labelKey: 'portal.layout.navDashboard' },
  { path: '/portal/orders', labelKey: 'portal.layout.navOrders' },
  { path: '/portal/returns', labelKey: 'portal.layout.navReturns' },
  { path: '/portal/payments', labelKey: 'portal.layout.navPayments' },
  { path: '/portal/reconciliations', labelKey: 'portal.layout.navReconciliations' },
  { path: '/portal/products', labelKey: 'portal.layout.navProducts' },
  { path: '/portal/color-cards', labelKey: 'portal.layout.navColorCards' },
];

const activeNav = computed(() => {
  const exact = navItems.find(item => item.path === route.path);
  if (exact) return exact.path;
  // 订单详情 /portal/orders/:id 高亮「订单」
  const parent = navItems
    .filter(item => item.path !== '/portal' && route.path.startsWith(`${item.path}/`))
    .sort((a, b) => b.path.length - a.path.length)[0];
  return parent ? parent.path : '/portal';
});

const displayName = computed(
  () => userStore.userInfo?.real_name || userStore.userInfo?.username || ''
);

async function handleLogout(): Promise<void> {
  await userStore.logout();
  router.push('/login');
}
</script>

<style scoped>
.portal-layout {
  display: flex;
  flex-direction: column;
  min-height: 100vh;
  background: var(--el-fill-color-light);
}

.portal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 20px;
  background: var(--el-bg-color);
  border-bottom: 1px solid var(--el-border-color-light);
}

.portal-brand {
  display: flex;
  flex-direction: column;
}

.portal-brand__title {
  font-size: 18px;
  font-weight: 600;
  color: var(--el-text-color-primary);
}

.portal-brand__subtitle {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}

.portal-user {
  display: flex;
  align-items: center;
  gap: 12px;
}

.portal-user__name {
  font-size: 14px;
  color: var(--el-text-color-regular);
}

.portal-nav {
  background: var(--el-bg-color);
  border-bottom: 1px solid var(--el-border-color-light);
}

.portal-nav :deep(.el-menu) {
  border-bottom: none;
}

.portal-main {
  flex: 1;
  padding: 16px;
}

@media (max-width: 768px) {
  .portal-header {
    padding: 10px 12px;
  }

  .portal-main {
    padding: 10px;
  }

  .portal-brand__title {
    font-size: 16px;
  }
}
</style>
