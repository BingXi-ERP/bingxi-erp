<!--
  PortalDashboard.vue - 客户门户概览
  数据源：GET /customer-portal/dashboard（PortalDashboardView 三字段）。
  receivable_balance 是后端 Decimal 出参的十进制字符串，展示走 formatDecimalText，不 Number 化。
-->
<template>
  <div class="portal-dashboard">
    <h2 class="portal-page-title">{{ t('portal.dashboard.title') }}</h2>

    <div v-loading="loading" class="dashboard-cards">
      <el-card v-if="!error" shadow="hover" class="dashboard-card">
        <div class="dashboard-card__label">{{ t('portal.dashboard.orderCount') }}</div>
        <div class="dashboard-card__value">{{ data?.order_count ?? 0 }}</div>
      </el-card>
      <el-card v-if="!error" shadow="hover" class="dashboard-card">
        <div class="dashboard-card__label">{{ t('portal.dashboard.inTransitCount') }}</div>
        <div class="dashboard-card__value">{{ data?.in_transit_count ?? 0 }}</div>
      </el-card>
      <el-card v-if="!error" shadow="hover" class="dashboard-card">
        <div class="dashboard-card__label">{{ t('portal.dashboard.receivableBalance') }}</div>
        <div class="dashboard-card__value">{{ balanceText }}</div>
      </el-card>
    </div>

    <el-alert
      v-if="error"
      :title="t('portal.dashboard.loadFailed')"
      type="error"
      :closable="false"
      show-icon
    >
      <el-button size="small" @click="fetchDashboard">{{ t('portal.common.retry') }}</el-button>
    </el-alert>

    <el-card v-if="!error" shadow="never" class="dashboard-hint">
      <p>{{ t('portal.dashboard.hint') }}</p>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { getPortalDashboard, type PortalDashboard } from '@/api/customer-portal';
import { formatDecimalText } from '@/utils/money';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

const data = ref<PortalDashboard | null>(null);
const loading = ref(false);
const error = ref(false);

const balanceText = computed(() =>
  data.value ? formatDecimalText(data.value.receivable_balance) : '0'
);

const fetchDashboard = async () => {
  loading.value = true;
  error.value = false;
  try {
    const res = await getPortalDashboard();
    data.value = res.data;
  } catch (e) {
    logger.error(t('portal.dashboard.loadFailed'), e);
    error.value = true;
  } finally {
    loading.value = false;
  }
};

onMounted(() => {
  fetchDashboard();
});
</script>

<style scoped>
.portal-page-title {
  margin: 0 0 16px;
  font-size: 20px;
  color: var(--el-text-color-primary);
}

.dashboard-cards {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 16px;
}

.dashboard-card__label {
  font-size: 13px;
  color: var(--el-text-color-secondary);
}

.dashboard-card__value {
  margin-top: 8px;
  font-size: 26px;
  font-weight: 600;
  color: var(--el-text-color-primary);
}

.dashboard-hint {
  margin-top: 16px;
}

.dashboard-hint p {
  margin: 0;
  font-size: 13px;
  color: var(--el-text-color-secondary);
}
</style>
