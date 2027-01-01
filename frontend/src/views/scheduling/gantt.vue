<template>
  <div class="outsourcing-gantt" :aria-label="t('outsourcing.gantt.pageAriaLabel')">
    <el-card shadow="hover" class="gantt-card">
      <template #header>
        <div class="card-header">
          <div>
            <span class="card-title">{{ t('outsourcing.gantt.cardHeader') }}</span>
            <span class="card-note">{{ t('outsourcing.gantt.derivedNote') }}</span>
          </div>
          <div class="card-actions">
            <span class="summary">{{ t('outsourcing.gantt.summary', { ...summary }) }}</span>
            <el-button :loading="loading" size="small" @click="refresh">
              {{ t('common.refresh') }}
            </el-button>
          </div>
        </div>
      </template>

      <div class="gantt-body">
        <el-table
          v-loading="loading"
          :data="rows"
          border
          size="small"
          :empty-text="t('outsourcing.gantt.emptyOrders')"
          class="gantt-table"
        >
          <el-table-column
            :label="t('outsourcing.gantt.columnOrderNo')"
            prop="orderNo"
            min-width="160"
          />
          <el-table-column
            :label="t('outsourcing.gantt.columnProduct')"
            prop="productName"
            min-width="140"
          />
          <el-table-column :label="t('outsourcing.gantt.columnStage')" width="100">
            <template #default="{ row }">
              <el-tag size="small">{{ row.stageLabel }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnProcessor')" min-width="160">
            <template #default="{ row }">
              <span>{{ row.processor }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnPlannedStart')" width="120">
            <template #default="{ row }">
              <span>{{ row.plannedStart }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnPlannedEnd')" width="120">
            <template #default="{ row }">
              <span>{{ row.plannedEnd }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnActualStart')" width="120">
            <template #default="{ row }">
              <span>{{ row.actualStart }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnActualEnd')" width="120">
            <template #default="{ row }">
              <span>{{ row.actualEnd }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnStatus')" width="130">
            <template #default="{ row }">
              <StatusTag v-if="row.status" :color-key="row.statusColorKey" :type="row.statusType">
                {{ row.statusLabel }}
              </StatusTag>
              <span v-else>-</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnDelayDays')" width="100">
            <template #default="{ row }">
              <span v-if="row.delayDays != null">{{ row.delayDays }}</span>
              <span v-else>-</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnCompletion')" width="120">
            <template #default="{ row }">
              <span v-if="row.completionPercent != null">{{ row.completionPercent }}%</span>
              <span v-else>-</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnSource')" min-width="180">
            <template #default="{ row }">
              <span :title="row.source">{{ row.source }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('outsourcing.gantt.columnTimeline')" width="180">
            <template #default="{ row }">
              <div
                v-if="row.barStart"
                class="gantt-bar"
                :class="{ 'gantt-bar-status': row.status }"
                :style="barStyle(row)"
                :title="barTooltip(row)"
              >
                <span class="gantt-bar-label">{{ row.barStart }}</span>
              </div>
              <span v-else>-</span>
            </template>
          </el-table-column>
        </el-table>

        <div class="gantt-legend">
          <span class="legend-item">
            <span class="legend-dot legend-dot-planned"></span>
            {{ t('outsourcing.gantt.legendPlanned') }}
          </span>
          <span class="legend-item">
            <span class="legend-dot legend-dot-actual"></span>
            {{ t('outsourcing.gantt.legendActual') }}
          </span>
          <span class="legend-range"> {{ timeline.start }} ~ {{ timeline.end }} </span>
        </div>
      </div>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { toDateMillis } from './composables/useOutsourcingGantt';
import { useOutsourcingGantt } from './composables/useOutsourcingGantt';
import type { OutsourcingGanttRow } from './composables/useOutsourcingGantt';
import StatusTag from '@/components/StatusTag.vue';

const { t } = useI18n({ useScope: 'global' });
const g = useOutsourcingGantt();

const { loading, rows, timeline, summary } = g;

/** 甘特条在时间轴上的位置与宽度（状态条以颜色区分，缺日期不渲染） */
const barStyle = (row: OutsourcingGanttRow): Record<string, string> => {
  const startMs = toDateMillis(timeline.value.start);
  const endMs = toDateMillis(timeline.value.end);
  if (!row.barStart || startMs == null || endMs == null || endMs - startMs <= 0) return {};
  const total = endMs - startMs;
  const rowStart = toDateMillis(row.barStart) ?? startMs;
  const startPct = ((rowStart - startMs) / total) * 100;
  const rowEndMs = row.barEnd ? (toDateMillis(row.barEnd) ?? endMs) : endMs;
  const endPct = Math.max(startPct, ((rowEndMs - startMs) / total) * 100);
  const width = Math.max(2, endPct - startPct);
  return {
    left: `${startPct}%`,
    width: `${width}%`,
  };
};

const barTooltip = (row: OutsourcingGanttRow): string => {
  const planned = `${row.barStart} ~ ${row.barEnd}`;
  const actual = row.status
    ? `${t('outsourcing.gantt.legendActual')}: ${row.actualStart} ~ ${row.actualEnd}`
    : '';
  return [planned, actual].filter(Boolean).join('\n');
};

const refresh = () => {
  void g.fetch();
};

onMounted(refresh);
</script>

<style scoped>
.gantt-card .card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.gantt-card .card-title {
  font-size: 16px;
  font-weight: 600;
}

.gantt-card .card-note {
  display: block;
  font-size: 12px;
  color: var(--bx-text-secondary);
}

.card-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.summary {
  font-size: 12px;
  color: var(--bx-text-secondary);
}

.gantt-body {
  position: relative;
}

.gantt-table {
  width: 100%;
}

.gantt-bar {
  position: relative;
  height: 18px;
  margin: 0 4px;
  border-radius: 3px;
  background: var(--bx-bg-subtle);
}

.gantt-bar-status {
  background: var(--bx-color-primary-light);
}

.gantt-bar-label {
  position: absolute;
  left: 6px;
  top: 0;
  font-size: 12px;
  line-height: 18px;
  color: var(--bx-text-secondary);
  white-space: nowrap;
}

.gantt-legend {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-top: 12px;
  font-size: 12px;
  color: var(--bx-text-secondary);
}

.legend-item {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.legend-dot {
  width: 10px;
  height: 10px;
  border-radius: 2px;
  display: inline-block;
}

.legend-dot-planned {
  background: var(--bx-bg-subtle);
  border: 1px solid var(--bx-border-base);
}

.legend-dot-actual {
  background: var(--bx-color-primary-light);
}

.legend-range {
  margin-left: auto;
}

/* 窄屏：甘特横向滚动 + 工具栏自适应，避免内容被压扁 */
@media (max-width: 767px) {
  .outsourcing-gantt .gantt-scroll {
    overflow-x: auto;
  }
}
</style>
