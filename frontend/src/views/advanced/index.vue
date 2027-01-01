<template>
  <div class="advanced-page">
    <el-tabs v-model="activeTab" @tab-change="(tab: string | number) => loadTab(tab)">
      <el-tab-pane :label="t('advancedModule.tabAi')" name="ai">
        <AdvancedAiPanel
          :forecast-period="ai.forecastPeriod.value"
          :forecast-product-id="ai.forecastProductId.value"
          :forecast-products="ai.forecastProducts.value"
          :forecast-loading="ai.forecastLoading.value"
          :forecast-result="ai.forecastResult.value"
          :run-sales-forecast="ai.runSalesForecast"
          :inventory-loading="ai.inventoryLoading.value"
          :inventory-result="ai.inventoryResult.value"
          :run-inventory-optimization="ai.runInventoryOptimization"
          :anomaly-type="ai.anomalyType.value"
          :anomaly-loading="ai.anomalyLoading.value"
          :anomaly-result="ai.anomalyResult.value"
          :run-anomaly-detection="ai.runAnomalyDetection"
          :recommend-loading="ai.recommendLoading.value"
          :recommendation-result="ai.recommendationResult.value"
          :get-recommendations="ai.getRecommendations"
          :format-money="ai.formatMoney"
          @update:forecast-period="(v: string) => (ai.forecastPeriod.value = v)"
          @update:forecast-product-id="(v: number | undefined) => (ai.forecastProductId.value = v)"
          @update:anomaly-type="(v: string) => (ai.anomalyType.value = v)"
        />
      </el-tab-pane>

      <el-tab-pane :label="t('advancedModule.tabReport')" name="report">
        <AdvancedReportPanel
          :report-templates="rpt.reportTemplates.value"
          :report-loading="rpt.reportLoading.value"
          :report-load-failed="rpt.reportLoadFailed.value"
          :report-result-visible="rpt.reportResultVisible.value"
          :report-data="rpt.reportData.value"
          :report-columns="rpt.reportColumns.value"
          :execute-report="rpt.executeReport"
          :export-report="rpt.exportReport"
          @update:report-result-visible="(v: boolean) => (rpt.reportResultVisible.value = v)"
          @retry-load="rpt.fetchReportTemplates()"
        />
      </el-tab-pane>

      <el-tab-pane :label="t('advancedModule.tabSubscription')" name="subscription">
        <SubscriptionPanel />
      </el-tab-pane>

      <el-tab-pane :label="t('advancedModule.tabRecipe')" name="recipe">
        <AdvancedRecipePanel
          :recipe-form="rcp.recipeForm.value"
          :recipe-loading="rcp.recipeLoading.value"
          :recipe-result="rcp.recipeResult.value"
          :run-recipe-optimization="rcp.runRecipeOptimization"
          @update:recipe-form="
            v => {
              rcp.recipeForm.value = v;
            }
          "
        />
      </el-tab-pane>

      <el-tab-pane :label="t('advancedModule.tabQuality')" name="quality">
        <AdvancedQualityPanel
          :quality-form="qlt.qualityForm.value"
          :quality-loading="qlt.qualityLoading.value"
          :quality-result="qlt.qualityResult.value"
          :run-quality-prediction="qlt.runQualityPrediction"
          @update:quality-form="
            v => {
              qlt.qualityForm.value = v;
            }
          "
        />
      </el-tab-pane>
    </el-tabs>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { loadIfNot, createLazyLoader } from '@/utils/lazy-loader';
import { useAi } from './composables/useAi';
import { useRpt } from './composables/useRpt';
import { useRcp } from './composables/useRcp';
import { useQlt } from './composables/useQlt';
import AdvancedAiPanel from './components/AdvancedAiPanel.vue';
import AdvancedReportPanel from './components/AdvancedReportPanel.vue';
import AdvancedRecipePanel from './components/AdvancedRecipePanel.vue';
import AdvancedQualityPanel from './components/AdvancedQualityPanel.vue';
import SubscriptionPanel from './components/SubscriptionPanel.vue';

const { t } = useI18n({ useScope: 'global' });

const activeTab = ref('ai');
const hasLoaded = createLazyLoader();

// 在父组件集中创建所有 composable 实例
// 子组件通过 props 接收需要的数据与函数（保证行为完全一致）
const ai = useAi();
const rpt = useRpt();
const rcp = useRcp();
const qlt = useQlt();

// 各 tab 懒加载映射：只登记「进入 tab 时有可预取的列表数据」的面。
// ai / recipe / quality 三个面是用户点按钮触发的计算面板（runSalesForecast /
// getRecommendations / runRecipeOptimization / runQualityPrediction），取数依赖面板内
// 表单入参，未运行前由面板自身的 el-empty 空态承接，不存在挂载期预取语义，
// 因此不给它们挂空函数装成加载器。
const tabLoaders: Record<string, () => void> = {
  report: rpt.fetchReportTemplates,
};

const loadTab = (tabName: string | number) => {
  const key = String(tabName);
  if (tabLoaders[key]) {
    loadIfNot(key, tabLoaders[key], hasLoaded);
  }
};

const initPage = () => {
  loadTab(activeTab.value);
  void ai.loadForecastProducts();
};

onMounted(() => {
  initPage();
});
</script>

<style scoped>
.advanced-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}
.page-title {
  font-size: 20px;
  font-weight: 600;
  color: var(--bx-text-primary);
  margin: 0;
}
.card-header {
  font-weight: 600;
}
.mb-20 {
  margin-bottom: 20px;
}
.mb-10 {
  margin-bottom: 10px;
}
.mb-12 {
  margin-bottom: 12px;
}
.report-result {
  max-height: 60vh;
  overflow: auto;
}
.metric-label {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 6px;
}
.metric-sub {
  font-size: 12px;
  color: var(--bx-text-secondary);
  margin-top: 4px;
}
.form-hint {
  display: block;
  font-size: 12px;
  color: var(--bx-text-secondary);
  margin-top: 4px;
}
.rec-list {
  list-style: none;
  padding-left: 0;
  margin: 0;
}
.rec-list li {
  margin-bottom: 8px;
}

@media (max-width: 767px) {
  .advanced-page {
    padding: 12px;
  }
}
</style>
