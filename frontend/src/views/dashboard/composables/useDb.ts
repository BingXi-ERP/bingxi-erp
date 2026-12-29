// Dashboard 主业务 composable
// 拆分自 Dashboard.vue（P14 批 2 I-3 ）
// 业务领域：仪表板（overview + 2 图表数据 + 日期范围 + 趋势天数）
// 行为完全保持一致（仅结构重构）
import { reactive, ref, watch } from 'vue';
import { msg } from '@/utils/message';
import {
  getDashboardOverview,
  getDashboardSalesStats,
  getDashboardInventoryStats,
} from '@/api/dashboard';
import type { DashboardOverview, SalesDataPoint, InventoryByCategory } from '@/api/dashboard';
import { logger, logAuxLoadFailure } from '@/utils/logger';
import { i18n } from '@/i18n';

/** Dashboard 主业务 composable（返回 reactive 包装的字段，父组件可直接 .字段 解包） */
export const useDb = () => {
  // 日期范围 + 趋势天数
  const dateRange = ref<[Date, Date] | null>(null);
  const trendDays = ref(7);

  // 概览数据（后端 ApiResponse.data 为 Option，取不到时回落到零值概览）
  const overviewDefaults = (): DashboardOverview => ({
    total_products: 0,
    total_warehouses: 0,
    total_orders: 0,
    total_sales: '0',
    low_stock_count: 0,
    pending_orders: 0,
    monthly_sales: '0',
    recent_activities: [],
  });
  const stats = ref<DashboardOverview>(overviewDefaults());
  // 首轮概览加载中：统计卡片据此显示占位而非 0，避免「先 0 后变真实值」的跳变
  const statsLoading = ref(true);

  // 图表数据
  const trendData = ref<SalesDataPoint[]>([]);
  const categoryDistribution = ref<InventoryByCategory[]>([]);

  // 获取概览数据
  const fetchDashboardData = async () => {
    statsLoading.value = true;
    try {
      const res = await getDashboardOverview();
      stats.value = res.data ?? overviewDefaults();
    } catch (error: unknown) {
      // 拦截器（request.ts showErrorOnce）已弹出统一错误提示；
      // 此处仅记录日志与回落数据，不再重复 ElMessage 避免同刻出现多条 toast。
      logAuxLoadFailure(msg.translate('loadDashboardDataFailed'), error);
      stats.value = overviewDefaults();
    } finally {
      statsLoading.value = false;
    }
  };

  // 获取图表数据
  const fetchChartData = async () => {
    try {
      const [salesRes, inventoryRes] = await Promise.all([
        getDashboardSalesStats(),
        getDashboardInventoryStats(),
      ]);
      trendData.value = salesRes.data?.daily_sales ?? [];
      categoryDistribution.value = inventoryRes.data?.by_category ?? [];
    } catch (error: unknown) {
      //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
      logAuxLoadFailure(i18n.global.t('dashboard.message.loadChartDataFailed'), error);
      trendData.value = [];
      categoryDistribution.value = [];
    }
  };

  // 刷新最新活动（同时刷新概览 + 图表）
  const refreshActivities = async () => {
    await Promise.all([fetchDashboardData(), fetchChartData()]);
    msg.success('refreshSuccess');
  };

  // 日期变化 → 重新拉取概览
  const handleDateChange = async () => {
    await fetchDashboardData();
  };

  // 趋势天数变化 → 重新拉取销售统计
  const handleTrendDaysChange = async () => {
    try {
      const res = await getDashboardSalesStats();
      trendData.value = res.data?.daily_sales ?? [];
    } catch (error) {
      logger.error(i18n.global.t('dashboard.message.loadSalesTrendFailed'), error);
      trendData.value = [];
    }
  };

  // 监听趋势天数变化
  watch(trendDays, () => {
    handleTrendDaysChange();
  });

  return reactive({
    dateRange,
    trendDays,
    stats,
    statsLoading,
    trendData,
    categoryDistribution,
    fetchDashboardData,
    fetchChartData,
    refreshActivities,
    handleDateChange,
    handleTrendDaysChange,
  });
};
