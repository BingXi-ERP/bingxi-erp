<!--
  DashboardStatistics.vue - Dashboard 8 统计卡片（2 行 × 4 卡：面料/库存/订单/客户 + 今日/待处理/预警/销售）
  拆分自 Dashboard.vue（P14 批 2 I-3 ）
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-row :gutter="20" class="stats-row">
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card">
        <div class="stat-content">
          <div class="stat-icon fabric-icon">
            <el-icon><Folder /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.fabricTotal') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.fabric_count ?? 0 }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card">
        <div class="stat-content">
          <div class="stat-icon inventory-icon">
            <el-icon><Box /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.inventoryTotal') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>
                {{ formatNumber(stats.inventory_weight_kg) }}
                <span class="stat-unit">{{ t('dashboard.stat.inventoryWeightUnit') }}</span>
              </template>
            </div>
            <div class="stat-sub">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else
                >≈ {{ formatNumber(stats.inventory_total) }}
                {{ t('dashboard.stat.inventoryLengthUnit') }}</template
              >
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card">
        <div class="stat-content">
          <div class="stat-icon order-icon">
            <el-icon><Document /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.monthOrders') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.total_orders }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card">
        <div class="stat-content">
          <div class="stat-icon customer-icon">
            <el-icon><User /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.customerTotal') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.customer_count ?? 0 }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
  </el-row>

  <el-row :gutter="20" class="stats-row">
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card highlight">
        <div class="stat-content">
          <div class="stat-icon today-icon">
            <el-icon><Calendar /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.todayOrders') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.today_orders ?? 0 }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card warning">
        <div class="stat-content">
          <div class="stat-icon pending-icon">
            <el-icon><Clock /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.pendingOrders') }}</div>
            <router-link
              v-permission="PERMISSIONS.SALES_ORDER_READ"
              :to="{ path: '/sales', query: { status: 'pending' } }"
              class="stat-link"
            >
              {{ t('dashboard.stat.viewPendingOrders') }}
            </router-link>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.pending_orders }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card danger">
        <div class="stat-content">
          <div class="stat-icon alert-icon">
            <el-icon><Warning /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.lowStockAlert') }}</div>
            <router-link
              v-permission="PERMISSIONS.STOCK_READ"
              :to="{ path: '/inventory', query: { section: 'alert' } }"
              class="stat-link"
            >
              {{ t('dashboard.stat.viewStockAlerts') }}
            </router-link>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ stats.low_stock_count }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
    <el-col :xs="24" :sm="12" :lg="6">
      <el-card shadow="hover" class="stat-card">
        <div class="stat-content">
          <div class="stat-icon activity-icon">
            <el-icon><TrendCharts /></el-icon>
          </div>
          <div class="stat-info">
            <div class="stat-label">{{ t('dashboard.stat.monthSales') }}</div>
            <div class="stat-value">
              <el-skeleton-item v-if="props.loading" variant="text" style="width: 60px" />
              <template v-else>{{ formatCurrency(stats.monthly_sales) }}</template>
            </div>
          </div>
        </div>
      </el-card>
    </el-col>
  </el-row>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import {
  Folder,
  Box,
  Document,
  User,
  Calendar,
  Clock,
  Warning,
  TrendCharts,
} from '@element-plus/icons-vue';
import type { DashboardOverview } from '@/api/dashboard';
import { PERMISSIONS } from '@/constants/permissions';
import { formatNumber, formatCurrency } from '../composables/dbFmts';

const { t } = useI18n({ useScope: 'global' });

const props = withDefaults(defineProps<{ stats: DashboardOverview; loading?: boolean }>(), {
  loading: false,
});
</script>

<style scoped>
.stat-link {
  color: var(--el-color-primary);
  font-size: 13px;
}

.stats-row {
  margin-bottom: 20px;
}

.stat-card {
  border-radius: 12px;
  transition: all 0.3s ease;
}

.stat-card:hover {
  transform: translateY(-4px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
}

.stat-card.highlight {
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}

.stat-card.highlight .stat-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-card.highlight .stat-label,
.stat-card.highlight .stat-value {
  color: white;
}

.stat-card.warning {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-warm-end) 0%,
    var(--bx-gradient-warm-start) 100%
  );
}

.stat-card.warning .stat-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-card.warning .stat-label,
.stat-card.warning .stat-value {
  color: white;
}

.stat-card.danger {
  background: linear-gradient(135deg, #ff9a9e 0%, #fecfef 100%);
}

.stat-card.danger .stat-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-card.danger .stat-label,
.stat-card.danger .stat-value {
  color: white;
}

.stat-content {
  display: flex;
  align-items: center;
  gap: 16px;
}

.stat-icon {
  width: 56px;
  height: 56px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 28px;
}

.stat-icon.fabric-icon {
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
  color: white;
}

.stat-icon.inventory-icon {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-cool-start) 0%,
    var(--bx-gradient-cool-end) 100%
  );
  color: white;
}

.stat-icon.order-icon {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-success-start) 0%,
    var(--bx-gradient-success-end) 100%
  );
  color: white;
}

.stat-icon.customer-icon {
  background: linear-gradient(135deg, #fa709a 0%, #fee140 100%);
  color: white;
}

.stat-icon.today-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-icon.pending-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-icon.alert-icon {
  background: rgba(255, 255, 255, 0.2);
  color: white;
}

.stat-icon.activity-icon {
  background: linear-gradient(135deg, #30cfd0 0%, #330867 100%);
  color: white;
}

.stat-info {
  flex: 1;
}

.stat-label {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 4px;
}

.stat-value {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
  line-height: 1.2;
}
.stat-unit {
  font-size: 14px;
  font-weight: 400;
  color: var(--bx-text-secondary);
}
.stat-sub {
  font-size: 12px;
  color: var(--bx-text-secondary);
  margin-top: 2px;
}
</style>
