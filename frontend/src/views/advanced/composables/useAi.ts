/**
 * useAi - AI 智能分析 tab 业务逻辑 composable
 * 任务编号: P13 批 1 B3 I-1（拆分 advanced/index.vue 第 1 个 tab）
 */
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ref } from 'vue';
import { ElMessage } from 'element-plus';
import { i18n } from '@/i18n';
import { msg } from '@/utils/message';
import { formatDecimalAmount } from '@/utils/money';
import { logger } from '@/utils/logger';
import type { ApiResponse } from '@/types/api';
import { getProductList, type Product } from '@/api/product';
import {
  forecastSales,
  optimizeInventory,
  detectAnomalies,
  getRecommendations as getRecommendationsApi,
} from '@/api/advanced';

//   P2-1 修复：定义 AI 分析结果接口类型，替代 any
export interface ForecastResult {
  sales_amount: string;
  order_count: number;
  confidence: number;
  trend: string;
}

export interface InventoryOptimizationItem {
  product_name: string;
  suggestion: string;
  priority: string;
}

export interface InventoryResult {
  summary: string;
  items: InventoryOptimizationItem[];
}

export interface AnomalyItem {
  item: string;
  type: string;
  description: string;
  severity: string;
}

export interface RecommendationItem {
  type: string;
  created_at: string;
  content: string;
}

/**
 * AI 智能分析 tab 业务逻辑封装
 * 包含销售预测、库存优化、异常检测、智能推荐四个子模块
 */
export function useAi() {
  // 销售预测状态
  const forecastPeriod = ref('3m');
  const forecastProductId = ref<number | undefined>(undefined);
  const forecastProducts = ref<Product[]>([]);
  const forecastLoading = ref(false);
  //   P2-1 修复：ref<any> 改为具体接口类型
  const forecastResult = ref<ForecastResult | null>(null);

  // 库存优化状态
  const inventoryLoading = ref(false);
  const inventoryResult = ref<InventoryResult | null>(null);

  // 异常检测状态
  const anomalyType = ref('sales');
  const anomalyLoading = ref(false);
  const anomalyResult = ref<AnomalyItem[] | null>(null);

  // 智能推荐状态
  const recommendLoading = ref(false);
  const recommendationResult = ref<RecommendationItem[] | null>(null);

  /**
   * 格式化金额为人民币字符串
   */
  const formatMoney = (amount: string) => `¥${formatDecimalAmount(amount, 2)}`;

  /**
   * 加载销售预测可选物料列表
   */
  const loadForecastProducts = async () => {
    try {
      const res = await getProductList({ page: 1, page_size: 100, status: 'active' });
      forecastProducts.value = res.data.items;
      logger.info('[useAi] 销售预测物料选项加载成功', { count: res.data.items.length });
    } catch (e: unknown) {
      logger.error('[useAi] 销售预测物料选项加载失败', e);
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(i18n.global.t('advancedModule.ai.forecastMaterialLoadFailed'));
      }
    }
  };

  /**
   * 执行销售预测
   */
  const runSalesForecast = async () => {
    // 前置引导：未选物料不发请求，避免触发后端 400/VALIDATION_ERROR
    if (forecastProductId.value == null) {
      ElMessage.warning(i18n.global.t('advancedModule.ai.forecastMaterialRequired'));
      return;
    }
    forecastLoading.value = true;
    try {
      //   P2-1 修复：res: any 改为 ApiResponse<ForecastResult>
      const res = (await forecastSales({
        period: forecastPeriod.value,
        product_id: forecastProductId.value,
      })) as ApiResponse<ForecastResult>;
      forecastResult.value = res.data;
      logger.info('[useAi] 销售预测成功', { product_id: forecastProductId.value });
      msg.success('predictionComplete');
    } catch (e: unknown) {
      //   P2-1 修复：catch (e: any) 改为 unknown + 类型守卫
      logger.error('[useAi] 销售预测失败', e);
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) || msg.translate('predictionFailed')
        );
      }
    } finally {
      forecastLoading.value = false;
    }
  };

  /**
   * 执行库存优化
   */
  const runInventoryOptimization = async () => {
    inventoryLoading.value = true;
    try {
      const res = (await optimizeInventory()) as ApiResponse<InventoryResult>;
      inventoryResult.value = res.data;
      msg.success('optimizationSuggestionsGenerated');
    } catch (e: unknown) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) || msg.translate('generationFailed')
        );
      }
    } finally {
      inventoryLoading.value = false;
    }
  };

  /**
   * 执行异常检测
   */
  const runAnomalyDetection = async () => {
    anomalyLoading.value = true;
    try {
      const res = (await detectAnomalies({ data_type: anomalyType.value })) as ApiResponse<
        AnomalyItem[]
      >;
      anomalyResult.value = res.data;
      msg.success('detectionComplete');
    } catch (e: unknown) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) || msg.translate('detectionFailed')
        );
      }
    } finally {
      anomalyLoading.value = false;
    }
  };

  /**
   * 获取智能推荐
   */
  const getRecommendations = async () => {
    recommendLoading.value = true;
    try {
      const res = (await getRecommendationsApi()) as ApiResponse<RecommendationItem[]>;
      recommendationResult.value = res.data;
      msg.success('recommendationsFetched');
    } catch (e: unknown) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(
          (e instanceof Error ? e.message : String(e)) || msg.translate('fetchFailed')
        );
      }
    } finally {
      recommendLoading.value = false;
    }
  };

  return {
    // 销售预测
    forecastPeriod,
    forecastProductId,
    forecastProducts,
    loadForecastProducts,
    forecastLoading,
    forecastResult,
    runSalesForecast,
    // 库存优化
    inventoryLoading,
    inventoryResult,
    runInventoryOptimization,
    // 异常检测
    anomalyType,
    anomalyLoading,
    anomalyResult,
    runAnomalyDetection,
    // 智能推荐
    recommendLoading,
    recommendationResult,
    getRecommendations,
    // 工具函数
    formatMoney,
  };
}
