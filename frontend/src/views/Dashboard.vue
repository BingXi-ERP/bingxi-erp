<!--
  Dashboard.vue - 仪表盘（拆分重构版）
  任务编号: P14 批 2 I-3 
  拆分：549 行 → ~100 行 + 4 子组件 + 1 composable + 1 工具
  行为完全保持一致（仅结构重构）
  注：路由直接引用 views/Dashboard.vue，组件放在子目录 dashboard/
-->
<template>
  <div class="dashboard">
    <div class="dashboard-header">
      <h1 class="dashboard-title">{{ t('dashboard.headerTitle') }}</h1>
      <el-date-picker
        v-model="db.dateRange"
        type="daterange"
        :range-separator="t('dashboard.dateRange.to')"
        :start-placeholder="t('dashboard.dateRange.startPlaceholder')"
        :end-placeholder="t('dashboard.dateRange.endPlaceholder')"
        @change="db.handleDateChange"
      />
    </div>

    <DashboardStatistics :stats="db.stats" :loading="db.statsLoading" />

    <el-row :gutter="20" class="charts-row">
      <el-col :xs="24" :lg="16">
        <DashboardTrend
          :data="db.trendData"
          :days="db.trendDays"
          @update:days="(v: number) => (db.trendDays = v)"
        />
      </el-col>
      <el-col :xs="24" :lg="8">
        <DashboardPie :data="db.categoryDistribution" />
      </el-col>
    </el-row>

    <el-row :gutter="20" class="activities-row">
      <el-col :span="24">
        <DashboardActivityTable
          v-permission="PERMISSIONS.DASHBOARD_READ"
          :data="db.activities"
          :loading="db.activitiesLoading"
          :failed="db.activitiesFailed"
          @refresh="db.refreshActivities"
        />
      </el-col>
    </el-row>
  </div>
</template>

<script setup lang="ts">
import { onMounted } from 'vue';
import { PERMISSIONS } from '@/constants/permissions';
import { useI18n } from 'vue-i18n';
import { useDb } from './dashboard/composables/useDb';
import DashboardStatistics from './dashboard/components/DashboardStatistics.vue';
import DashboardTrend from './dashboard/components/DashboardTrend.vue';
import DashboardPie from './dashboard/components/DashboardPie.vue';
import DashboardActivityTable from './dashboard/components/DashboardActivityTable.vue';

const { t } = useI18n({ useScope: 'global' });

// 业务状态
const db = useDb();

onMounted(async () => {
  // 两路数据无依赖，并行发起以省去一个串行 RTT；各自内部已有 catch，失败互不影响
  await Promise.all([db.fetchDashboardData(), db.fetchChartData(), db.fetchActivities()]);
});
</script>

<style scoped>
.dashboard {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}

.dashboard-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px 24px;
  margin-bottom: 24px;
}

.dashboard-title {
  flex: 1 1 auto;
  min-width: 0;
  font-size: 28px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0;
  overflow-wrap: anywhere;
}

.dashboard-header :deep(.el-date-editor) {
  flex: 0 0 auto;
  max-width: 100%;
}

.charts-row {
  margin-bottom: 20px;
}

.activities-row {
  margin-bottom: 20px;
}

:deep(.el-card__header) {
  padding: 16px 20px;
  border-bottom: 1px solid var(--bx-border-lighter);
}

:deep(.el-card__body) {
  padding: 20px;
}

@media (max-width: 767px) {
  .dashboard {
    padding: 12px;
  }
}
</style>
