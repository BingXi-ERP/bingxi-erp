<script setup lang="ts">
/**
 * P3-4 BI 多维分析 - 销售分析主页面
 *
 * 功能：
 * 1. KPI 概览（总销售/订单数/客单价/同比/环比）
 * 2. 销售趋势图（折线图，ECharts）
 * 3. 客户排行（柱状图）
 * 4. 产品分布（饼图）
 * 5. 区域热力（柱状图）
 * 6. 利润分析
 * 7. 多维筛选 + 钻取
 */
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { msg } from '@/utils/message';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { echarts } from '@/utils/echarts';
import type { ECharts } from '@/utils/echarts';
import {
  getKpiSummary,
  getSalesTrend,
  getSalesByCustomer,
  getSalesByProduct,
  getSalesByRegion,
  getProfitAnalysis,
  getDrilldownYearToMonth,
  getSalesByCategory,
  getDrilldownMonthToDay,
  getDrilldownCustomerToOrder,
  getDrilldownProductToOrder,
  postSlice,
  postDice,
  postRollup,
  postPivot,
} from '@/api/bi';
import { unwrapBi } from '@/api/bi';
import type {
  BiMoney,
  KpiSummary,
  TimeSeriesPoint,
  CustomerRank,
  ProductRank,
  RegionStat,
  ProfitAnalysis,
  CategoryStat,
  CustomerOrderDrilldown,
  ProductOrderDrilldown,
} from '@/api/bi';
import logger, { logAuxLoadFailure } from '@/utils/logger';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { formatDecimalText } from '@/utils/money';
import { isGlobalErrorShown } from '@/api/global-error-mark';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const kpi = ref<KpiSummary | null>(null);

// 同比增长率文案：后端无法计算时返回 null，显示"无同比数据"而非伪造成 0%
const yoyGrowthText = computed(() => {
  const g = kpi.value?.yoy_growth;
  return g === null || g === undefined
    ? t('biSalesAnalysis.kpi.noYoyData')
    : t('biSalesAnalysis.kpi.yoyGrowth', { value: g.toFixed(1) });
});

// 环比增长率文案：后端无法计算时返回 null，显示"无环比数据"而非伪造成 0%
const momGrowthText = computed(() => {
  const g = kpi.value?.mom_growth;
  return g === null || g === undefined
    ? t('biSalesAnalysis.kpi.noMomData')
    : t('biSalesAnalysis.kpi.momGrowth', { value: g.toFixed(1) });
});
const trend = ref<TimeSeriesPoint[]>([]);
const customers = ref<CustomerRank[]>([]);
const products = ref<ProductRank[]>([]);
const regions = ref<RegionStat[]>([]);
const profit = ref<ProfitAnalysis | null>(null);
const monthlyData = ref<TimeSeriesPoint[]>([]);

const trendChartRef = ref<HTMLDivElement>();
const customerChartRef = ref<HTMLDivElement>();
const productChartRef = ref<HTMLDivElement>();
const regionChartRef = ref<HTMLDivElement>();

let trendChart: ECharts | null = null;
let customerChart: ECharts | null = null;
let productChart: ECharts | null = null;
let regionChart: ECharts | null = null;

async function loadAll() {
  try {
    const [k, tr, c, p, r, prof] = await Promise.all([
      getKpiSummary(),
      getSalesTrend(30),
      getSalesByCustomer(10),
      getSalesByProduct(10),
      getSalesByRegion(),
      getProfitAnalysis(),
    ]);
    kpi.value = unwrapBi(k);
    trend.value = unwrapBi(tr);
    customers.value = unwrapBi(c);
    products.value = unwrapBi(p);
    regions.value = unwrapBi(r);
    profit.value = unwrapBi(prof);

    // 钻取 2026 年 → 月
    const monthly = await getDrilldownYearToMonth(2026);
    monthlyData.value = unwrapBi(monthly);

    renderCharts();
  } catch (e) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('biSalesAnalysis.message.loadFailed'));
    logAuxLoadFailure(t('biSalesAnalysis.message.loadFailed'), e);
  }
}

function renderCharts() {
  // 1. 销售趋势
  if (trendChartRef.value) {
    trendChart = echarts.init(trendChartRef.value);
    trendChart.setOption({
      title: { text: t('biSalesAnalysis.chart.salesTrendTitle'), left: 'center' },
      tooltip: { trigger: 'axis', valueFormatter: chartMoneyText },
      xAxis: { type: 'category', data: trend.value.map(p => p.period) },
      yAxis: { type: 'value' },
      series: [
        {
          name: t('biSalesAnalysis.chart.salesAmount'),
          data: trend.value.map(p => p.total_amount),
          type: 'line',
          smooth: true,
          itemStyle: { color: 'var(--bx-color-primary)' },
        },
        {
          name: t('biSalesAnalysis.chart.profit'),
          data: trend.value.map(p => p.profit_amount),
          type: 'line',
          smooth: true,
          itemStyle: { color: 'var(--bx-color-success)' },
        },
      ],
    });
  }

  // 2. 客户排行
  if (customerChartRef.value) {
    customerChart = echarts.init(customerChartRef.value);
    customerChart.setOption({
      title: { text: t('biSalesAnalysis.chart.customerRankTitle'), left: 'center' },
      tooltip: { trigger: 'axis', valueFormatter: chartMoneyText },
      xAxis: { type: 'value' },
      yAxis: { type: 'category', data: customers.value.map(c => c.customer_name).reverse() },
      series: [
        {
          type: 'bar',
          data: customers.value.map(c => c.total_amount).reverse(),
          itemStyle: { color: 'var(--bx-color-warning)' },
        },
      ],
    });
  }

  // 3. 产品分布
  if (productChartRef.value) {
    productChart = echarts.init(productChartRef.value);
    productChart.setOption({
      title: { text: t('biSalesAnalysis.chart.productDistTitle'), left: 'center' },
      tooltip: { trigger: 'item', valueFormatter: chartMoneyText },
      series: [
        {
          name: t('biSalesAnalysis.chart.salesAmount'),
          type: 'pie',
          radius: '50%',
          data: products.value.map(p => ({
            name: p.product_name,
            value: p.total_amount,
          })),
        },
      ],
    });
  }

  // 4. 区域热力
  if (regionChartRef.value) {
    regionChart = echarts.init(regionChartRef.value);
    regionChart.setOption({
      title: { text: t('biSalesAnalysis.chart.regionDistTitle'), left: 'center' },
      tooltip: { trigger: 'axis', valueFormatter: chartMoneyText },
      xAxis: { type: 'category', data: regions.value.map(r => r.region) },
      yAxis: { type: 'value' },
      series: [
        {
          type: 'bar',
          data: regions.value.map(r => r.total_amount),
          itemStyle: { color: 'var(--bx-color-danger)' },
        },
      ],
    });
  }
}

/**
 * 金额展示：后端 BI 金额一律是十进制文本（`BiMoney`），不得经 Number 中转后再格式化
 * ——`Intl.NumberFormat`/`Number` 会先做二进制转换，把 `999999999999.99` 一类金额的末位改写。
 * 这里交给 formatDecimalText 做纯文本千分位分组、去尾零；非法文本显示占位符。
 */
function formatCurrency(value: BiMoney | undefined) {
  if (value === undefined) return '—';
  if (!/^-?\d+(?:\.\d+)?$/.test(value)) return '—';
  return `¥${formatDecimalText(value)}`;
}

/**
 * 图表 tooltip/轴标签的金额文本：ECharts 绘图内部会按需把数据值转成坐标，
 * 但展示文本必须回到十进制字符串域，禁止在源码里把金额 `Number()` 化。
 * 合法十进制文本交给 formatDecimalText（千分位、去尾零）；其余原样回显，避免脏值抛错打断渲染。
 */
function chartMoneyText(value: unknown): string {
  const text = typeof value === 'string' ? value : String(value);
  return /^-?\d+(?:\.\d+)?$/.test(text) ? formatDecimalText(text) : text;
}

// ===== 品类统计 =====
const categories = ref<CategoryStat[]>([]);
const categoryLoading = ref(false);

async function loadCategory() {
  categoryLoading.value = true;
  try {
    const res = await getSalesByCategory();
    categories.value = unwrapBi(res);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      msg.error('legacyNotice87');
    }
    logger.error(t('biSalesAnalysis.message.logCategoryFailed'), e);
  } finally {
    categoryLoading.value = false;
  }
}

// ===== 钻取中心 =====
const monthDrill = reactive({ year: '2026', month: '1' });
const customerDrillId = ref('');
const productDrillId = ref('');
const monthToDayData = ref<TimeSeriesPoint[]>([]);
const customerOrderDrill = ref<CustomerOrderDrilldown | null>(null);
const productOrderDrill = ref<ProductOrderDrilldown | null>(null);

async function loadMonthToDay() {
  const year = Number(monthDrill.year);
  const month = Number(monthDrill.month);
  if (!year || !month || month < 1 || month > 12) {
    ElMessage.warning(t('biSalesAnalysis.message.invalidYearMonth'));
    return;
  }
  customerOrderDrill.value = null;
  productOrderDrill.value = null;
  try {
    const res = await getDrilldownMonthToDay(year, month);
    monthToDayData.value = unwrapBi(res);
  } catch (e) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('biSalesAnalysis.message.monthToDayFailed'));
    logger.error(t('biSalesAnalysis.message.monthToDayFailed'), e);
  }
}

async function loadCustomerToOrder() {
  const id = Number(customerDrillId.value);
  if (!id) {
    ElMessage.warning(t('biSalesAnalysis.message.invalidCustomerId'));
    return;
  }
  monthToDayData.value = [];
  productOrderDrill.value = null;
  try {
    const res = await getDrilldownCustomerToOrder(id);
    customerOrderDrill.value = unwrapBi(res);
  } catch (e) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('biSalesAnalysis.message.customerToOrderFailed'));
    logAuxLoadFailure(t('biSalesAnalysis.message.customerToOrderFailed'), e);
  }
}

async function loadProductToOrder() {
  const id = Number(productDrillId.value);
  if (!id) {
    ElMessage.warning(t('biSalesAnalysis.message.invalidProductId'));
    return;
  }
  monthToDayData.value = [];
  customerOrderDrill.value = null;
  try {
    const res = await getDrilldownProductToOrder(id);
    productOrderDrill.value = unwrapBi(res);
  } catch (e) {
    if (!isGlobalErrorShown(e)) ElMessage.error(t('biSalesAnalysis.message.productToOrderFailed'));
    logAuxLoadFailure(t('biSalesAnalysis.message.productToOrderFailed'), e);
  }
}

// ===== 多维分析：切片/切块/上卷/透视 =====
interface FilterRow {
  field: string;
  value: string;
  errors: { field?: string; value?: string };
}
const createFilterRow = (): FilterRow => ({ field: '', value: '', errors: {} });
const multiFiltersRows = ref<FilterRow[]>([createFilterRow()]);
const multiFiltersError = ref('');
const multiForm = reactive({ dimension: '' });
const rollupForm = reactive({ from: '', to: '' });
const pivotForm = reactive({ row: '', col: '', measure: 'total_amount' });
const multiResult = ref('');

function addFilterRow() {
  multiFiltersError.value = '';
  multiFiltersRows.value = [...multiFiltersRows.value, createFilterRow()];
}
function removeFilterRow(index: number) {
  multiFiltersError.value = '';
  const next = multiFiltersRows.value.filter((_, i) => i !== index);
  multiFiltersRows.value = next.length ? next : [createFilterRow()];
}
function buildFilters(): Record<string, unknown> | null {
  multiFiltersError.value = '';
  const seen = new Set<string>();
  let valid = true;
  multiFiltersRows.value.forEach((row, index) => {
    row.errors = {};
    if (!row.field.trim()) {
      row.errors.field = t('biSalesAnalysis.multi.filterRowRequired', {
        row: index + 1,
        message: t('biSalesAnalysis.multi.filterFieldRequired'),
      });
      valid = false;
    } else if (seen.has(row.field.trim())) {
      row.errors.field = t('biSalesAnalysis.multi.filterRowRequired', {
        row: index + 1,
        message: t('biSalesAnalysis.multi.filterFieldDuplicate'),
      });
      valid = false;
    } else {
      seen.add(row.field.trim());
    }
    if (row.value.trim() === '') {
      row.errors.value = t('biSalesAnalysis.multi.filterRowRequired', {
        row: index + 1,
        message: t('biSalesAnalysis.multi.filterValueRequired'),
      });
      valid = false;
    }
  });
  if (!valid) return null;
  return Object.fromEntries(
    multiFiltersRows.value.map(row => [row.field.trim(), row.value.trim()])
  );
}
async function runSlice() {
  if (!multiForm.dimension) {
    msg.warning('legacyNotice123');
    return;
  }
  const filters = buildFilters();
  if (!filters) return;
  try {
    const res = await postSlice(multiForm.dimension, filters);
    multiResult.value = JSON.stringify(res.data, null, 2);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      msg.error('legacyNotice14');
    }
    logger.error(t('biSalesAnalysis.message.logSliceFailed'), e);
  }
}

async function runDice() {
  const filters = buildFilters();
  if (!filters) return;
  try {
    const res = await postDice(filters);
    multiResult.value = JSON.stringify(res.data, null, 2);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      msg.error('legacyNotice13');
    }
    logger.error(t('biSalesAnalysis.message.logDiceFailed'), e);
  }
}

async function runRollup() {
  if (!rollupForm.from || !rollupForm.to) {
    msg.warning('legacyNotice122');
    return;
  }
  try {
    const res = await postRollup(rollupForm.from, rollupForm.to);
    multiResult.value = JSON.stringify(res.data, null, 2);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      msg.error('legacyNotice5');
    }
    logger.error(t('biSalesAnalysis.message.logRollupFailed'), e);
  }
}

async function runPivot() {
  if (!pivotForm.row || !pivotForm.col || !pivotForm.measure) {
    msg.warning('legacyNotice115');
    return;
  }
  try {
    const res = await postPivot(pivotForm.row, pivotForm.col, pivotForm.measure);
    multiResult.value = JSON.stringify(res.data, null, 2);
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      msg.error('legacyNotice134');
    }
    logger.error(t('biSalesAnalysis.message.logPivotFailed'), e);
  }
}

onMounted(() => {
  loadAll();
  window.addEventListener('resize', resizeCharts);
});

onBeforeUnmount(() => {
  // 清理 window resize 监听器，防止组件卸载后内存泄漏
  // 多次进入 BI 销售分析页面时，旧的 listener 不释放会持续累积，导致内存占用线性增长
  window.removeEventListener('resize', resizeCharts);
});

function resizeCharts() {
  trendChart?.resize();
  customerChart?.resize();
  productChart?.resize();
  regionChart?.resize();
}

// 断点切换后图表容器宽度变化，下一帧重算 ECharts 画布尺寸（与甘特图同范式）
watch(isPhone, () => nextTick(resizeCharts));
</script>

<template>
  <div class="bi-sales-analysis">
    <h2>{{ $t('biSalesAnalysis.title') }}</h2>

    <!-- 1. KPI 概览 -->
    <div class="kpi-row">
      <el-card class="kpi-card">
        <div class="kpi-label">{{ $t('biSalesAnalysis.kpi.totalSales') }}</div>
        <div class="kpi-value">{{ formatCurrency(kpi?.total_sales) }}</div>
        <div class="kpi-trend up">{{ yoyGrowthText }}</div>
      </el-card>
      <el-card class="kpi-card">
        <div class="kpi-label">{{ $t('biSalesAnalysis.kpi.orderCount') }}</div>
        <div class="kpi-value">{{ kpi?.order_count ?? '—' }}</div>
        <div class="kpi-trend up">{{ momGrowthText }}</div>
      </el-card>
      <el-card class="kpi-card">
        <div class="kpi-label">{{ $t('biSalesAnalysis.kpi.customerCount') }}</div>
        <div class="kpi-value">{{ kpi?.customer_count ?? '—' }}</div>
      </el-card>
      <el-card class="kpi-card">
        <div class="kpi-label">{{ $t('biSalesAnalysis.kpi.avgOrderValue') }}</div>
        <div class="kpi-value">{{ formatCurrency(kpi?.avg_order_value) }}</div>
      </el-card>
      <el-card class="kpi-card">
        <div class="kpi-label">{{ $t('biSalesAnalysis.kpi.grossMargin') }}</div>
        <div class="kpi-value">{{ profit?.gross_margin?.toFixed(1) ?? '—' }}%</div>
      </el-card>
    </div>

    <p v-if="isPhone" class="bi-scroll-hint">
      {{ t('biSalesAnalysis.mobileScrollHint') }}
    </p>

    <!-- 2. 销售趋势 -->
    <el-card class="chart-card">
      <div class="bi-scroll" :class="{ 'bi-scroll-phone': isPhone }">
        <div
          ref="trendChartRef"
          class="bi-chart-container"
          style="width: 100%; height: 320px"
        ></div>
      </div>
    </el-card>

    <!-- 3. 客户排行 + 产品分布 -->
    <el-row :gutter="16">
      <el-col :span="12">
        <el-card class="chart-card">
          <div class="bi-scroll" :class="{ 'bi-scroll-phone': isPhone }">
            <div
              ref="customerChartRef"
              class="bi-chart-container"
              style="width: 100%; height: 360px"
            ></div>
          </div>
        </el-card>
      </el-col>
      <el-col :span="12">
        <el-card class="chart-card">
          <div class="bi-scroll" :class="{ 'bi-scroll-phone': isPhone }">
            <div
              ref="productChartRef"
              class="bi-chart-container"
              style="width: 100%; height: 360px"
            ></div>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <!-- 4. 区域热力 -->
    <el-card class="chart-card">
      <div class="bi-scroll" :class="{ 'bi-scroll-phone': isPhone }">
        <div
          ref="regionChartRef"
          class="bi-chart-container"
          style="width: 100%; height: 320px"
        ></div>
      </div>
    </el-card>

    <!-- 5. 月度钻取 -->
    <el-card class="chart-card">
      <h3>{{ $t('biSalesAnalysis.monthly.title', { year: 2026 }) }}</h3>
      <el-table
        :data="monthlyData"
        stripe
        :aria-label="$t('biSalesAnalysis.monthly.tableAriaLabel')"
      >
        <el-table-column prop="period" :label="$t('biSalesAnalysis.monthly.period')" width="120" />
        <el-table-column prop="total_amount" :label="$t('biSalesAnalysis.monthly.totalAmount')">
          <template #default="{ row }">{{ formatCurrency(row.total_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="order_count"
          :label="$t('biSalesAnalysis.monthly.orderCount')"
          width="120"
        />
        <el-table-column
          prop="quantity"
          :label="$t('biSalesAnalysis.monthly.quantity')"
          width="120"
        />
        <el-table-column prop="profit_amount" :label="$t('biSalesAnalysis.monthly.profitAmount')">
          <template #default="{ row }">{{ formatCurrency(row.profit_amount) }}</template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 6. 品类统计 -->
    <el-card class="chart-card">
      <div class="section-toolbar">
        <h3>{{ $t('biSalesAnalysis.category.title') }}</h3>
        <el-button
          type="primary"
          plain
          size="small"
          :loading="categoryLoading"
          @click="loadCategory"
        >
          {{ $t('biSalesAnalysis.category.loadButton') }}
        </el-button>
      </div>
      <el-table v-if="categories.length" :data="categories" stripe>
        <el-table-column
          prop="category"
          :label="$t('biSalesAnalysis.category.column')"
          min-width="140"
        />
        <el-table-column prop="total_amount" :label="$t('biSalesAnalysis.monthly.totalAmount')">
          <template #default="{ row }">{{ formatCurrency(row.total_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="percentage"
          :label="$t('biSalesAnalysis.category.percentage')"
          width="120"
        />
      </el-table>
    </el-card>

    <!-- 7. 钻取中心：月→日 / 客户→订单 / 产品→订单 -->
    <el-card class="chart-card">
      <h3>{{ $t('biSalesAnalysis.drill.title') }}</h3>
      <div class="drill-toolbar">
        <el-input
          v-model="monthDrill.year"
          :placeholder="$t('biSalesAnalysis.drill.yearPlaceholder')"
          style="width: 120px"
        />
        <el-input
          v-model="monthDrill.month"
          :placeholder="$t('biSalesAnalysis.drill.monthPlaceholder')"
          style="width: 120px"
        />
        <el-button type="primary" plain @click="loadMonthToDay">{{
          $t('biSalesAnalysis.drill.monthToDayButton')
        }}</el-button>
        <el-input
          v-model="customerDrillId"
          :placeholder="$t('biSalesAnalysis.drill.customerIdPlaceholder')"
          style="width: 120px"
        />
        <el-button type="primary" plain @click="loadCustomerToOrder">{{
          $t('biSalesAnalysis.drill.customerToOrderButton')
        }}</el-button>
        <el-input
          v-model="productDrillId"
          :placeholder="$t('biSalesAnalysis.drill.productIdPlaceholder')"
          style="width: 120px"
        />
        <el-button type="primary" plain @click="loadProductToOrder">{{
          $t('biSalesAnalysis.drill.productToOrderButton')
        }}</el-button>
      </div>

      <el-table v-if="monthToDayData.length" :data="monthToDayData" stripe class="drill-table">
        <el-table-column prop="period" :label="$t('biSalesAnalysis.drill.date')" width="130" />
        <el-table-column prop="total_amount" :label="$t('biSalesAnalysis.monthly.totalAmount')">
          <template #default="{ row }">{{ formatCurrency(row.total_amount) }}</template>
        </el-table-column>
        <el-table-column
          prop="order_count"
          :label="$t('biSalesAnalysis.monthly.orderCount')"
          width="110"
        />
        <el-table-column
          prop="quantity"
          :label="$t('biSalesAnalysis.monthly.quantity')"
          width="110"
        />
      </el-table>

      <el-table
        v-if="customerOrderDrill !== null"
        :data="customerOrderDrill.orders"
        stripe
        class="drill-table"
        :aria-label="$t('biSalesAnalysis.drill.customerOrderTableAriaLabel')"
      >
        <el-table-column prop="order_id" :label="$t('biSalesAnalysis.drill.orderId')" width="120" />
        <el-table-column prop="amount" :label="$t('biSalesAnalysis.drill.amount')">
          <template #default="{ row }">{{ formatCurrency(row.amount) }}</template>
        </el-table-column>
        <el-table-column prop="date" :label="$t('biSalesAnalysis.drill.date')" width="130" />
      </el-table>

      <el-table
        v-if="productOrderDrill !== null"
        :data="productOrderDrill.orders"
        stripe
        class="drill-table"
        :aria-label="$t('biSalesAnalysis.drill.productOrderTableAriaLabel')"
      >
        <el-table-column prop="order_id" :label="$t('biSalesAnalysis.drill.orderId')" width="120" />
        <el-table-column
          prop="quantity"
          :label="$t('biSalesAnalysis.drill.quantity')"
          width="110"
        />
        <el-table-column prop="amount" :label="$t('biSalesAnalysis.drill.amount')">
          <template #default="{ row }">{{ formatCurrency(row.amount) }}</template>
        </el-table-column>
      </el-table>
    </el-card>

    <!-- 8. 多维分析：切片 / 切块 / 上卷 / 透视 -->
    <el-card class="chart-card">
      <h3>{{ $t('biSalesAnalysis.multi.title') }}</h3>
      <div class="drill-toolbar">
        <el-input
          v-model="multiForm.dimension"
          :placeholder="$t('biSalesAnalysis.multi.sliceDimensionPlaceholder')"
          style="width: 130px"
        />
        <el-button type="primary" plain @click="addFilterRow">{{
          $t('biSalesAnalysis.multi.filterAddRow')
        }}</el-button>
        <el-table
          :data="multiFiltersRows"
          border
          size="small"
          class="multi-filter-table"
          :aria-label="$t('biSalesAnalysis.multi.filterAria')"
        >
          <el-table-column type="index" label="#" width="48" align="center" />
          <el-table-column :label="$t('biSalesAnalysis.multi.filterField')" min-width="140">
            <template #default="{ row }">
              <el-input
                v-model="row.field"
                :class="{ 'is-invalid': row.errors.field }"
                @input="row.errors.field = ''"
              />
              <div v-if="row.errors.field" class="filter-row-error">
                {{ row.errors.field }}
              </div>
            </template>
          </el-table-column>
          <el-table-column :label="$t('biSalesAnalysis.multi.filterValue')" min-width="140">
            <template #default="{ row }">
              <el-input
                v-model="row.value"
                :class="{ 'is-invalid': row.errors.value }"
                @input="row.errors.value = ''"
              />
              <div v-if="row.errors.value" class="filter-row-error">
                {{ row.errors.value }}
              </div>
            </template>
          </el-table-column>
          <el-table-column width="76" align="center">
            <template #header>{{ $t('biSalesAnalysis.multi.filterOperation') }}</template>
            <template #default="{ $index }">
              <el-button link type="danger" size="small" @click="removeFilterRow($index)">
                {{ $t('biSalesAnalysis.multi.filterDeleteRow') }}
              </el-button>
            </template>
          </el-table-column>
        </el-table>
        <div v-if="multiFiltersError" class="filter-row-error">
          {{ multiFiltersError }}
        </div>
        <el-button type="primary" plain @click="runSlice">{{
          $t('biSalesAnalysis.multi.sliceButton')
        }}</el-button>
        <el-button type="primary" plain @click="runDice">{{
          $t('biSalesAnalysis.multi.diceButton')
        }}</el-button>
        <el-input
          v-model="rollupForm.from"
          :placeholder="$t('biSalesAnalysis.multi.rollupFromPlaceholder')"
          style="width: 130px"
        />
        <el-input
          v-model="rollupForm.to"
          :placeholder="$t('biSalesAnalysis.multi.rollupToPlaceholder')"
          style="width: 130px"
        />
        <el-button type="primary" plain @click="runRollup">{{
          $t('biSalesAnalysis.multi.rollupButton')
        }}</el-button>
      </div>
      <div class="drill-toolbar">
        <el-input
          v-model="pivotForm.row"
          :placeholder="$t('biSalesAnalysis.multi.pivotRowPlaceholder')"
          style="width: 130px"
        />
        <el-input
          v-model="pivotForm.col"
          :placeholder="$t('biSalesAnalysis.multi.pivotColPlaceholder')"
          style="width: 130px"
        />
        <el-input
          v-model="pivotForm.measure"
          :placeholder="$t('biSalesAnalysis.multi.pivotMeasurePlaceholder')"
          style="width: 200px"
        />
        <el-button type="primary" plain @click="runPivot">{{
          $t('biSalesAnalysis.multi.pivotButton')
        }}</el-button>
      </div>
      <pre v-if="multiResult" class="multi-result">{{ multiResult }}</pre>
    </el-card>
  </div>
</template>

<style scoped>
.bi-sales-analysis {
  padding: 20px;
}
.bi-sales-analysis h2 {
  margin-bottom: 20px;
}
.kpi-row {
  display: flex;
  gap: 16px;
  margin-bottom: 20px;
  flex-wrap: wrap;
}
.kpi-card {
  flex: 1;
  min-width: 180px;
  text-align: center;
}
.kpi-label {
  color: var(--bx-text-secondary);
  font-size: 14px;
}
.kpi-value {
  font-size: 28px;
  font-weight: bold;
  color: var(--bx-text-primary);
  margin: 8px 0;
}
.kpi-trend.up {
  color: var(--bx-color-success);
  font-size: 12px;
}
.kpi-trend.down {
  color: var(--bx-color-danger);
  font-size: 12px;
}
.chart-card {
  margin-bottom: 16px;
}
.section-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.section-toolbar h3 {
  margin: 0;
}
.drill-toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.drill-table {
  margin-top: 8px;
}
.multi-result {
  background: var(--el-fill-color-light);
  border-radius: 4px;
  padding: 12px;
  font-size: 12px;
  max-height: 360px;
  overflow: auto;
  white-space: pre-wrap;
  margin: 0;
}

@media (max-width: 767px) {
  .bi-sales-analysis {
    padding: 12px;
  }
}

.bi-scroll {
  min-width: 0;
}
.bi-scroll-phone {
  overflow-x: auto;
}
.bi-scroll-phone .bi-chart-container {
  min-width: 900px;
}
.bi-scroll-hint {
  margin: 0 0 8px;
  color: var(--el-text-color-secondary);
  font-size: 12px;
}
.multi-filter-table {
  margin: 8px 0;
  width: 100%;
}
.filter-row-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.multi-filter-table :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}
</style>
