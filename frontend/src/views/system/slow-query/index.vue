<!--
  SlowQueryView.vue - 慢查询审计查看页（P13 批 1 B-慢查询审计）
  任务编号: P13 批 1 G
  关联 spec: .2
  功能：
  - 分页 + 多维筛选（时间范围 / 最小执行时间 / 关键词）
  - V2Table 表格展示
  - TOP 10 卡片展示（按最大平均执行时间排序）
  - 手动刷新按钮
-->
<template>
  <div class="slow-query-view">
    <!-- TOP 10 卡片 -->
    <el-card shadow="hover" class="top-card">
      <template #header>
        <div class="card-header">
          <span class="card-title">{{
            t('system.slowQuery.title.top10', {
              range: stats?.time_range || t('system.slowQuery.timeRange.default'),
            })
          }}</span>
          <el-button type="primary" size="small" :loading="refreshing" @click="handleRefresh">
            <el-icon><Refresh /></el-icon>
            {{ t('system.slowQuery.button.refresh') }}
          </el-button>
        </div>
      </template>
      <el-row v-loading="statsLoading" :gutter="12">
        <el-col
          v-for="(item, idx) in stats?.top10 || []"
          :key="idx"
          :xs="24"
          :sm="12"
          :md="8"
          :lg="6"
          class="top-col"
        >
          <el-card class="top-item" shadow="hover">
            <div class="top-rank">#{{ idx + 1 }}</div>
            <div class="top-query" :title="item.query_text">
              {{ truncate(item.query_text, 60) }}
            </div>
            <div class="top-meta">
              <el-tag :type="getDurationTag(item.max_exec_time_ms)" size="small">
                {{ Number(item.max_exec_time_ms ?? 0).toFixed(1) }} ms
              </el-tag>
              <span class="top-calls">{{
                t('system.slowQuery.text.calls', { count: item.total_calls })
              }}</span>
            </div>
          </el-card>
        </el-col>
        <el-col v-if="!statsLoading && (!stats || stats.top10.length === 0)">
          <el-empty :description="t('system.slowQuery.empty.top')" />
        </el-col>
      </el-row>
    </el-card>

    <!-- 筛选 + 表格 -->
    <el-card shadow="hover" class="filter-card">
      <el-form
        :inline="!isPhone"
        :model="filterForm"
        :aria-label="t('system.slowQuery.aria.filterForm')"
        @submit.prevent="handleQuery"
      >
        <el-form-item :label="t('system.slowQuery.label.timeRange')">
          <el-date-picker
            v-model="filterForm.dateRange"
            type="datetimerange"
            :range-separator="t('system.slowQuery.common.to')"
            :start-placeholder="t('system.slowQuery.placeholder.startDate')"
            :end-placeholder="t('system.slowQuery.placeholder.endDate')"
            value-format="YYYY-MM-DDTHH:mm:ss[Z]"
            style="width: 360px"
          />
        </el-form-item>
        <el-form-item :label="t('system.slowQuery.label.minDuration')">
          <NumericInput
            v-model="filterForm.min_duration"
            :placeholder="t('system.slowQuery.placeholder.ms')"
            style="width: 140px"
            :min="0"
          />
        </el-form-item>
        <el-form-item :label="t('system.slowQuery.label.keyword')">
          <el-input
            v-model="filterForm.keyword"
            :placeholder="t('system.slowQuery.placeholder.sqlSnippet')"
            clearable
            style="width: 240px"
            @keyup.enter="handleQuery"
          />
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleQuery">
            <el-icon><Search /></el-icon>
            {{ t('system.slowQuery.button.query') }}
          </el-button>
          <el-button @click="handleReset">
            <el-icon><Refresh /></el-icon>
            {{ t('system.slowQuery.button.reset') }}
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="hover" class="table-card">
      <!-- 手机端：慢查询单列卡片，字段与桌面 columns 同源 -->
      <section v-if="isPhone" v-loading="loading" class="slow-query-mobile">
        <ul class="card-list" :aria-label="t('system.slowQuery.column.sqlText')">
          <li v-for="(row, index) in data" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('system.slowQuery.column.id') }}</dt>
                <dd>{{ row.id }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.capturedAt') }}</dt>
                <dd>{{ formatDateTime(row.captured_at) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.avgDuration') }}</dt>
                <dd>
                  <el-tag :type="getDurationTag(Number(row.execution_time_ms ?? 0))" size="small">
                    {{ Number(row.execution_time_ms ?? 0).toFixed(1) }} ms
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.calls') }}</dt>
                <dd>{{ row.calls }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.rowsExamined') }}</dt>
                <dd>{{ row.rows_examined }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.sqlText') }}</dt>
                <dd>{{ truncate(String(row.query_text ?? ''), 100) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('system.slowQuery.column.database') }}</dt>
                <dd>{{ row.database_name }}</dd>
              </div>
            </dl>
          </li>
        </ul>
        <ElPagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, next"
          @current-change="handlePageChange"
          @size-change="handleSizeChange"
        />
      </section>

      <V2Table
        v-if="!isPhone"
        :columns="columns"
        :data="data"
        :loading="loading"
        :page="page"
        :page-size="pageSize"
        :total="total"
        :height="500"
        row-key="id"
        :empty-text="t('system.slowQuery.empty.table')"
        @page-change="handlePageChange"
        @size-change="handleSizeChange"
      />
    </el-card>
  </div>
</template>

<script setup lang="ts">
/**
 * 慢查询审计查看页（P13 批 1 B-慢查询审计）
 * - 后端路由：/api/v1/erp/slow-queries（list / stats / refresh）
 */
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ref, reactive, onMounted, h, computed } from 'vue';
import NumericInput from '@/components/NumericInput.vue';
import { logAuxLoadFailure } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElTag, ElPagination } from 'element-plus';
import { Search, Refresh } from '@element-plus/icons-vue';
import V2Table from '@/components/V2Table/index.vue';
import type { ColumnDef } from '@/components/V2Table/types';
import { useTableApi } from '@/composables/useTableApi';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  getSlowQueryStats,
  refreshSlowQueries,
  type SlowQueryItem,
  type SlowQueryStatsResponse,
} from '@/api/slow-query';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// 慢查询统计响应
const stats = ref<SlowQueryStatsResponse | null>(null);
const statsLoading = ref(false);
const refreshing = ref(false);

// 筛选表单
const filterForm = reactive({
  dateRange: [] as string[],
  min_duration: undefined as number | undefined,
  keyword: '',
});

// ：接入 useTableApi，消除手写 page/pageSize/total/loading + loadData 重复
// API 返回 { items, total }，配置 listKey: 'items' 让 useTableApi 正确探测
const { data, loading, page, pageSize, total, refresh, setQueryParam } = useTableApi<SlowQueryItem>(
  {
    url: '/slow-queries',
    listKey: 'items',
    onError: (err: unknown) => {
      if (!isGlobalErrorShown(err)) {
        ElMessage.error(t('system.slowQuery.message.loadFailed'));
      }
    },
  }
);

// 表格列定义（computed 以响应语言切换）
const columns = computed<ColumnDef<SlowQueryItem>[]>(() => [
  { key: 'id', title: t('system.slowQuery.column.id'), width: 70 },
  {
    key: 'captured_at',
    title: t('system.slowQuery.column.capturedAt'),
    width: 170,
    formatter: row => formatDateTime(row.captured_at),
  },
  {
    key: 'execution_time_ms',
    title: t('system.slowQuery.column.avgDuration'),
    width: 120,
    renderCell: row => {
      const ms = Number(row.execution_time_ms ?? 0);
      return h(ElTag, { type: getDurationTag(ms), size: 'small' }, () => `${ms.toFixed(1)} ms`);
    },
  },
  { key: 'calls', title: t('system.slowQuery.column.calls'), width: 100 },
  { key: 'rows_examined', title: t('system.slowQuery.column.rowsExamined'), width: 110 },
  {
    key: 'query_text',
    title: t('system.slowQuery.column.sqlText'),
    minWidth: 360,
    formatter: row => truncate(String(row.query_text ?? ''), 100),
  },
  { key: 'database_name', title: t('system.slowQuery.column.database'), width: 120 },
]);

/**
 * 根据执行时间返回 el-tag 颜色（绿色 < 200ms / 黄色 < 500ms / 红色 >= 500ms）
 */
const getDurationTag = (ms: number): 'success' | 'warning' | 'danger' => {
  if (ms < 200) return 'success';
  if (ms < 500) return 'warning';
  return 'danger';
};

/**
 * 截断长字符串（前端展示用，避免长 SQL 撑爆布局）
 */
const truncate = (s: string, max: number): string => {
  if (!s) return '';
  return s.length > max ? s.slice(0, max) + '...' : s;
};

/**
 * ：同步筛选条件到 useTableApi.queryParams
 * useTableApi 自动 watch page/pageSize 变化触发重载，无需手动 loadData
 */
const syncQueryParams = () => {
  // 先清空旧筛选，再写入新值（避免上次筛选残留）
  setQueryParam('start_time', undefined);
  setQueryParam('end_time', undefined);
  setQueryParam('min_duration', undefined);
  setQueryParam('keyword', undefined);

  if (filterForm.dateRange && filterForm.dateRange.length === 2) {
    const startValue = filterForm.dateRange[0];
    const endValue = filterForm.dateRange[1];
    const start = new Date(
      /^\d{4}-\d{2}-\d{2}$/.test(startValue) ? startValue + 'T00:00:00' : startValue
    );
    const end = new Date(
      /^\d{4}-\d{2}-\d{2}$/.test(endValue) ? endValue + 'T23:59:59.999' : endValue
    );
    if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) {
      throw new Error('慢查询时间范围无法解析');
    }
    setQueryParam('start_time', start.toISOString());
    setQueryParam('end_time', end.toISOString());
  }
  if (filterForm.min_duration !== undefined && filterForm.min_duration !== null) {
    setQueryParam('min_duration', filterForm.min_duration);
  }
  if (filterForm.keyword.trim()) setQueryParam('keyword', filterForm.keyword.trim());
};

/**
 * 加载 TOP 10 统计（独立于 useTableApi，保留原 request 调用）
 */
const loadStats = async () => {
  statsLoading.value = true;
  try {
    stats.value = await getSlowQueryStats();
  } catch (err) {
    logAuxLoadFailure(t('system.slowQuery.message.statsFailed'), err);
  } finally {
    statsLoading.value = false;
  }
};

/**
 * 手动触发一次采集
 */
const handleRefresh = async () => {
  refreshing.value = true;
  try {
    const res = await refreshSlowQueries();
    ElMessage.success(res.message);
    // 刷新完成后重新加载列表（useTableApi.refresh）+ 统计
    await Promise.all([refresh(), loadStats()]);
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('system.slowQuery.message.refreshFailed'));
    }
  } finally {
    refreshing.value = false;
  }
};

/**
 * 查询按钮：同步筛选 + 重置到第一页 + 刷新
 */
const handleQuery = () => {
  syncQueryParams();
  page.value = 1;
  refresh();
};

/**
 * 重置筛选条件
 */
const handleReset = () => {
  filterForm.dateRange = [];
  filterForm.min_duration = undefined;
  filterForm.keyword = '';
  syncQueryParams();
  page.value = 1;
  refresh();
};

/**
 * 分页变化（useTableApi 自动 watch 重载，此处仅更新 page 值）
 */
const handlePageChange = (p: number) => {
  page.value = p;
};

/**
 * 每页大小变化（useTableApi 自动 watch 重载，切回第一页）
 */
const handleSizeChange = (s: number) => {
  pageSize.value = s;
  page.value = 1;
};

/**
 * 格式化日期时间
 */
const formatDateTime = (v: string | null | undefined): string => {
  if (!v) return '-';
  const d = new Date(v);
  if (isNaN(d.getTime())) return v;
  const pad = (n: number) => n.toString().padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
};

// ：useTableApi 构造时自动初始加载列表，onMounted 仅加载统计
onMounted(() => {
  loadStats();
});
</script>

<style scoped>
.slow-query-view {
  padding: 16px;
}
.top-card {
  margin-bottom: 16px;
}
.card-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.card-title {
  font-weight: 600;
  font-size: 14px;
}
.top-col {
  margin-bottom: 12px;
}
.top-item {
  position: relative;
}
.top-rank {
  position: absolute;
  top: 8px;
  right: 12px;
  font-size: 20px;
  font-weight: 700;
  color: var(--bx-color-danger);
}
.top-query {
  font-family: monospace;
  font-size: 12px;
  line-height: 1.4;
  color: var(--bx-text-primary);
  margin: 6px 0 8px;
  word-break: break-all;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
  height: 50px;
}
.top-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
}
.top-calls {
  color: var(--bx-text-secondary);
}
.filter-card {
  margin-bottom: 16px;
}
.table-card {
  margin-bottom: 16px;
}

.slow-query-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.slow-query-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.slow-query-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.slow-query-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.slow-query-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.slow-query-mobile .field-emphasis dd {
  font-weight: 500;
}
</style>
