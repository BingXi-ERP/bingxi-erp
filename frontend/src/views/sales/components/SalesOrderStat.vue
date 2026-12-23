<!--
  SalesOrderStat.vue - 销售订单列表 4 统计卡片
  拆分自 sales/views/OrderListView.vue（P14 批 2 I-3 ）
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-row :gutter="20" class="stats-cards">
    <el-col :xs="12" :sm="12" :lg="6">
      <el-card shadow="hover">
        <div class="stats-item">
          <div class="stats-label">{{ t('sales.stat.totalCount') }}</div>
          <div class="stats-value">{{ stats.totalCount }}</div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="12" :sm="12" :lg="6">
      <el-card shadow="hover">
        <div class="stats-item">
          <div class="stats-label">{{ t('sales.stat.pending') }}</div>
          <div class="stats-value warning">{{ stats.pendingCount }}</div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="12" :sm="12" :lg="6">
      <el-card shadow="hover">
        <div class="stats-item">
          <div class="stats-label">{{ t('sales.stat.approved') }}</div>
          <div class="stats-value success">{{ stats.approvedCount }}</div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="12" :sm="12" :lg="6">
      <el-card shadow="hover">
        <div class="stats-item">
          <div class="stats-label">{{ t('sales.stat.totalAmount') }}</div>
          <div class="stats-value highlight">¥{{ formatDecimalSafe(stats.totalAmount) }}</div>
        </div>
      </el-card>
    </el-col>
  </el-row>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { formatDecimalSafe } from '@/utils/money';

const { t } = useI18n({ useScope: 'global' });

// 销售订单统计类型
interface OlvStats {
  totalCount: number;
  pendingCount: number;
  approvedCount: number;
  totalAmount: number;
}

/**
 * 销售订单列表 4 统计卡片组件
 */
defineProps<{
  // 统计数据
  stats: OlvStats;
}>();
</script>

<style scoped>
.stats-cards {
  margin-bottom: 20px;
}
.stats-item {
  text-align: center;
  padding: 10px 0;
}
.stats-label {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 8px;
}
.stats-value {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
}
.stats-value.warning {
  color: var(--bx-color-warning);
}
.stats-value.success {
  color: var(--bx-color-success);
}
.stats-value.highlight {
  color: var(--bx-color-danger);
}
</style>
