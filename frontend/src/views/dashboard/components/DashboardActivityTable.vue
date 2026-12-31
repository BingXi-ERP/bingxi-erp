<template>
  <el-card shadow="hover">
    <template #header>
      <div class="card-header">
        <span>{{ t('dashboard.activityTable.title') }}</span>
        <el-button type="primary" link :loading="loading" @click="emit('refresh')">
          <el-icon><Refresh /></el-icon>
          {{ t('dashboard.activityTable.refresh') }}
        </el-button>
      </div>
    </template>
    <p>{{ t('dashboard.activityTable.scope') }}</p>
    <el-alert
      v-if="failed"
      :title="t('dashboard.message.loadActivitiesFailed')"
      type="error"
      :closable="false"
      show-icon
    >
      <el-button link type="primary" @click="emit('refresh')">
        {{ t('dashboard.activityTable.retry') }}
      </el-button>
    </el-alert>
    <el-table
      v-else
      v-loading="loading"
      :data="data"
      stripe
      style="width: 100%"
      :aria-label="t('dashboard.activityTable.ariaLabel')"
    >
      <el-table-column :label="t('dashboard.activityTable.colTime')" width="180">
        <template #default="{ row }">
          {{ row.created_at === null ? '—' : formatDateTime(row.created_at) }}
        </template>
      </el-table-column>
      <el-table-column :label="t('dashboard.activityTable.colType')" width="120">
        <template #default="{ row }">{{ actionLabel(row.action) }}</template>
      </el-table-column>
      <el-table-column :label="t('dashboard.activityTable.colContent')">
        <template #default="{ row }">
          <router-link v-if="activityTarget(row)" :to="activityTarget(row)!">
            {{ activityLabel(row) }}
          </router-link>
          <span v-else>{{ activityLabel(row) }}</span>
        </template>
      </el-table-column>
      <el-table-column :label="t('dashboard.activityTable.colUser')" width="120">
        <template #default="{ row }">{{ row.username === null ? '—' : row.username }}</template>
      </el-table-column>
    </el-table>
  </el-card>
</template>

<script setup lang="ts">
import { Refresh } from '@element-plus/icons-vue';
import { useI18n } from 'vue-i18n';
import type { RouteLocationRaw } from 'vue-router';
import type { Activity } from '@/api/dashboard';
import { hasRoutePermission } from '@/utils/permissions';
import { useUserStore } from '@/store/user';
import { PERMISSIONS } from '@/constants/permissions';
import { formatDateTime } from '@/utils';

const { t } = useI18n({ useScope: 'global' });
const userStore = useUserStore();
const hasPermission = (code: string) =>
  hasRoutePermission(code, userStore.userInfo?.permissions ?? []);
defineProps<{ data: Activity[]; loading: boolean; failed: boolean }>();
const emit = defineEmits<{ refresh: [] }>();

const actionLabel = (action: string) => {
  const keys: Record<string, string> = {
    CREATE: 'auditLog.opType.create',
    UPDATE: 'auditLog.opType.update',
    DELETE: 'auditLog.opType.delete',
    EXPORT: 'auditLog.opType.export',
    QUERY: 'auditLog.opType.query',
    OTHER: 'auditLog.opType.other',
  };
  return Object.hasOwn(keys, action) ? t(keys[action]!) : action;
};

/** 活动类型受控映射：后端 resource_name/resource_type 为英文模块码或操作码，
 *  按词表翻译；词表外原值原样展示，不猜测含义。 */
const resourceTypeLabel = (raw: string): string => {
  const keys: Record<string, string> = {
    sales: 'dashboard.activityTable.type.sales',
    purchase: 'dashboard.activityTable.type.purchase',
    inventory: 'dashboard.activityTable.type.inventory',
    production: 'dashboard.activityTable.type.production',
    quality: 'dashboard.activityTable.type.quality',
    finance: 'dashboard.activityTable.type.finance',
    quotations: 'dashboard.activityTable.type.quotations',
    orders: 'dashboard.activityTable.type.orders',
    bpm: 'dashboard.activityTable.type.bpm',
    customers: 'dashboard.activityTable.type.customers',
    suppliers: 'dashboard.activityTable.type.suppliers',
    dashboard: 'dashboard.activityTable.type.dashboard',
    notifications: 'dashboard.activityTable.type.notifications',
    csrf: 'dashboard.activityTable.type.csrf',
    permission_denied: 'dashboard.activityTable.type.permissionDenied',
  };
  const lower = raw.trim().toLowerCase();
  return Object.hasOwn(keys, lower) ? t(keys[lower]!) : raw;
};

const activityLabel = (activity: Activity) => {
  if (activity.resource_name !== null && activity.resource_name.trim() !== '') {
    return resourceTypeLabel(activity.resource_name);
  }
  if (activity.resource_type !== null && activity.resource_type.trim() !== '') {
    return resourceTypeLabel(activity.resource_type);
  }
  return actionLabel(activity.action);
};

// 只使用在册路由，不把审计中保存的 URL 直接交给导航。
const activityTarget = (activity: Activity): RouteLocationRaw | undefined => {
  const path = activity.request_path;
  if (path === null) return;
  if (/^\/api\/v1\/erp\/sales\/orders(?:\/|$)/.test(path)) {
    if (hasPermission(PERMISSIONS.SALES_ORDER_READ)) return { path: '/sales' };
  }
  if (/^\/api\/v1\/erp\/inventory\/stock(?:\/|$)/.test(path)) {
    if (hasPermission(PERMISSIONS.STOCK_READ)) return { path: '/inventory' };
  }
  if (/^\/api\/v1\/erp\/quotations(?:\/|$)/.test(path)) {
    if (hasPermission(PERMISSIONS.QUOTATION_READ)) return { path: '/quotations' };
  }
  return;
};
</script>

<style scoped>
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.card-header span {
  font-size: 16px;
  font-weight: 600;
  color: var(--bx-text-primary);
}
</style>
