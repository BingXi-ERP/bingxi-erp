<!--
  ApReportTab.vue - 应付报表中心
  四类报表查询：统计汇总 / 日报 / 月报 / 账龄分析
  数据源：/ap/reports/*（api/ap.ts 封装）
  出参形状以定稿 DTO 为唯一事实（api/ap.ts 的 APStatisticsData 等四个接口）：四个端点均返回
  单个聚合对象，对象里的标量键是汇总主体（一行），数组键是该报表的分组明细行集，各自成节；
  嵌套对象（月报 statistics）向下展开，汇总标量并入主汇总行。
-->
<template>
  <div class="ap-report-tab" :class="{ 'ap-report-tab--phone': isPhone }">
    <el-card shadow="never">
      <template #header>
        <div class="report-header">
          <el-radio-group v-model="reportType">
            <el-radio-button value="statistics">{{
              t('apModule.report.statistics')
            }}</el-radio-button>
            <el-radio-button value="daily">{{ t('apModule.report.daily') }}</el-radio-button>
            <el-radio-button value="monthly">{{ t('apModule.report.monthly') }}</el-radio-button>
            <el-radio-button value="aging">{{ t('apModule.report.aging') }}</el-radio-button>
          </el-radio-group>
          <el-button type="primary" :loading="loading" @click="fetchReport">
            {{ t('common.search') }}
          </el-button>
        </div>
      </template>

      <div v-if="isPhone" class="ap-report-mobile" :aria-label="t('apModule.tabs.report')">
        <section v-for="section in sections" :key="section.title" class="ap-report-section">
          <h4 v-if="sections.length > 1" class="section-title">{{ section.title }}</h4>
          <ul class="card-list">
            <li v-for="(row, index) in section.rows" :key="index" class="card-item">
              <dl class="card-fields">
                <div v-for="col in columnsOf(section.rows)" :key="col">
                  <dt>{{ col }}</dt>
                  <dd>{{ formatCell(row[col]) }}</dd>
                </div>
              </dl>
            </li>
          </ul>
        </section>
      </div>
      <div v-else class="ap-report-desktop">
        <section v-for="section in sections" :key="section.title" class="ap-report-section">
          <h4 v-if="sections.length > 1" class="section-title">{{ section.title }}</h4>
          <el-table :data="section.rows" border stripe max-height="480">
            <el-table-column
              v-for="col in columnsOf(section.rows)"
              :key="col"
              :prop="col"
              :label="col"
              min-width="120"
              align="right"
            >
              <template #default="{ row }">
                {{ formatCell(row[col]) }}
              </template>
            </el-table-column>
          </el-table>
        </section>
      </div>
      <el-empty v-if="!loading && !sections.length" :description="t('apModule.report.emptyTip')" />
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ref, computed } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  getAPStatisticsReport,
  getAPDailyReport,
  getAPMonthlyReport,
  getAPAgingReport,
} from '@/api/ap';

const { t } = useI18n({ useScope: 'global' });

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

type ReportType = 'statistics' | 'daily' | 'monthly' | 'aging';
type ReportRow = Record<string, unknown>;
interface ReportSection {
  title: string;
  rows: ReportRow[];
}

const reportType = ref<ReportType>('statistics');
const loading = ref(false);
const sections = ref<ReportSection[]>([]);

const isRecord = (value: unknown): value is ReportRow =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const columnsOf = (rows: ReportRow[]) => (rows.length ? Object.keys(rows[0]) : []);

// 后端 NaiveDate 出参为 YYYY-MM-DD；按本地日历取日，避免 UTC 换算把跨月当日挪到上一期。
const isoDate = (date: Date) =>
  `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
    date.getDate()
  ).padStart(2, '0')}`;

const splitAggregate = (
  value: ReportRow,
  path: string[]
): { summary: ReportRow; details: ReportSection[] } => {
  const summary: ReportRow = {};
  const details: ReportSection[] = [];
  for (const [key, field] of Object.entries(value)) {
    if (Array.isArray(field) && field.every(isRecord)) {
      details.push({ title: [...path, key].join('.'), rows: field });
    } else if (isRecord(field)) {
      const nested = splitAggregate(field, [...path, key]);
      Object.assign(summary, nested.summary);
      details.push(...nested.details);
    } else {
      summary[key] = field;
    }
  }
  return { summary, details };
};

const buildSections = (payload: unknown, type: ReportType): ReportSection[] => {
  if (!isRecord(payload)) {
    throw new Error('应付报表出参不是聚合对象，无法解析行集');
  }
  const { summary, details } = splitAggregate(payload, []);
  const built: ReportSection[] = [];
  if (Object.keys(summary).length) {
    built.push({ title: t(`apModule.report.${type}`), rows: [summary] });
  }
  for (const detail of details) {
    if (detail.rows.length) built.push(detail);
  }
  return built;
};

const fetchReport = async () => {
  loading.value = true;
  try {
    const now = new Date();
    const type = reportType.value;
    const res =
      type === 'daily'
        ? await getAPDailyReport(isoDate(now))
        : type === 'monthly'
          ? await getAPMonthlyReport(now.getFullYear(), now.getMonth() + 1)
          : type === 'statistics'
            ? await getAPStatisticsReport({
                start_date: isoDate(new Date(now.getFullYear(), now.getMonth(), 1)),
                end_date: isoDate(now),
              })
            : await getAPAgingReport();
    sections.value = buildSections(res.data, type);
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
    sections.value = [];
  } finally {
    loading.value = false;
  }
};

const formatCell = (value: unknown) => {
  if (typeof value === 'number') {
    return value.toLocaleString('zh-CN', { maximumFractionDigits: 2 });
  }
  return value ?? '-';
};

defineExpose({ refresh: fetchReport });
</script>

<style scoped>
.report-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.ap-report-mobile {
  min-width: 0;
}
.ap-report-section + .ap-report-section {
  margin-top: 16px;
}
.section-title {
  margin: 0 0 8px;
  color: var(--el-text-color-regular);
  font-size: 14px;
  font-weight: 600;
  line-height: 1.5;
}
.card-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0;
  list-style: none;
}
.card-item {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.card-fields {
  display: grid;
  gap: 12px;
  margin: 0;
}
.card-fields > div {
  min-width: 0;
}
.card-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.card-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.ap-report-tab--phone .report-header {
  flex-wrap: wrap;
  gap: 8px;
  align-items: flex-start;
}
.ap-report-tab--phone :deep(.el-radio-group) {
  width: 100%;
  flex-wrap: wrap;
  gap: 8px;
}
.ap-report-tab--phone :deep(.el-button) {
  min-width: 44px;
  min-height: 44px;
  margin-left: 0;
  white-space: normal;
  overflow-wrap: anywhere;
}
</style>
