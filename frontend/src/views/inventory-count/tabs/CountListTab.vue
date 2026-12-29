<!--
  CountListTab.vue - 库存盘点列表 Tab
  来源：原 inventoryCount/index.vue 中 列表/统计/过滤内容
  拆分日期：2026-06-15 B3-4
-->
<template>
  <div class="count-list">
    <el-row :gutter="20" class="stats-row">
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card">
          <div class="stat-content">
            <div class="stat-icon total-icon">
              <el-icon><Document /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('inventoryCount.listTab.statLabelTotal') }}</div>
              <div class="stat-value">{{ stats.total }}</div>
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
              <div class="stat-label">{{ t('inventoryCount.listTab.statusLabel.in_review') }}</div>
              <div class="stat-value">{{ stats.inReview }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card success">
          <div class="stat-content">
            <div class="stat-icon approved-icon">
              <el-icon><CircleCheck /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('inventoryCount.listTab.statLabelCompleted') }}</div>
              <div class="stat-value">{{ stats.completed }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
      <el-col :xs="24" :sm="12" :lg="6">
        <el-card shadow="hover" class="stat-card highlight">
          <div class="stat-content">
            <div class="stat-icon diff-icon">
              <el-icon><DataAnalysis /></el-icon>
            </div>
            <div class="stat-info">
              <div class="stat-label">{{ t('inventoryCount.listTab.statLabelDifference') }}</div>
              <div class="stat-value">{{ stats.difference }}</div>
            </div>
          </div>
        </el-card>
      </el-col>
    </el-row>

    <el-card shadow="hover" class="filter-card">
      <el-form
        :inline="!isPhone"
        :model="filterForm"
        class="filter-form"
        :aria-label="t('inventoryCount.listTab.ariaLabelFilter')"
      >
        <el-form-item :label="t('inventoryCount.listTab.labelCountNo')">
          <el-input
            v-model="filterForm.count_no"
            :placeholder="t('inventoryCount.listTab.placeholderCountNo')"
            clearable
          />
        </el-form-item>
        <el-form-item :label="t('inventoryCount.listTab.labelStatus')">
          <el-select
            v-model="filterForm.status"
            :placeholder="t('inventoryCount.listTab.placeholderStatus')"
            clearable
          >
            <el-option
              v-for="s in INVENTORY_COUNT_STATUSES"
              :key="s"
              :label="t(inventoryCountStatusLabelKey(s))"
              :value="s"
            />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleQuery">{{
            t('inventoryCount.listTab.buttonSearch')
          }}</el-button>
          <el-button @click="handleReset">{{ t('inventoryCount.listTab.buttonReset') }}</el-button>
          <!-- P2-10 修复（ v1 复审）：补齐 v-permission 按钮权限 -->
          <el-button
            v-permission="PERMISSIONS.COUNT_CREATE"
            type="primary"
            @click="emit('openForm', 'create', null)"
          >
            <el-icon><Plus /></el-icon>{{ t('inventoryCount.listTab.buttonCreate') }}
          </el-button>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="hover" class="table-card">
      <section v-if="isPhone" v-loading="loading" class="count-mobile">
        <ul class="card-list" :aria-label="t('inventoryCount.listTab.ariaLabelTable')">
          <li v-for="(row, index) in counts" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('inventoryCount.listTab.colCountNo') }}</dt>
                <dd>{{ row.count_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colCountDate') }}</dt>
                <dd>{{ formatDateOnly(String(row.count_date ?? '')) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colWarehouse') }}</dt>
                <dd>{{ row.warehouse_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colStatus') }}</dt>
                <dd>
                  <StatusTag :type="inventoryCountStatusTagType(row.status)" size="small">
                    {{ t(inventoryCountStatusLabelKey(row.status)) }}
                  </StatusTag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colCreatedBy') }}</dt>
                <dd>{{ row.created_by_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colCreatedAt') }}</dt>
                <dd>{{ formatDateTime(String(row.created_at ?? '')) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('inventoryCount.listTab.colCompletedAt') }}</dt>
                <dd>{{ row.completed_at }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="emit('openDetail', row)">
                {{ t('inventoryCount.listTab.buttonDetail') }}
              </el-button>
              <el-button
                v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
                @click="emit('openForm', 'edit', row)"
              >
                {{ t('inventoryCount.listTab.buttonEdit') }}
              </el-button>
              <el-button
                v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
                type="success"
                :loading="rowActing(row, 'submit')"
                :disabled="actingKey !== null"
                @click="handleSubmit(row)"
              >
                {{ t('inventoryCount.listTab.buttonComplete') }}
              </el-button>
              <el-button
                v-if="row.status === INVENTORY_COUNT_STATUS.IN_REVIEW"
                type="success"
                :loading="rowActing(row, 'approve')"
                :disabled="actingKey !== null"
                @click="handleApprove(row)"
              >
                {{ t('inventoryCount.listTab.buttonApprove') }}
              </el-button>
              <el-button
                v-if="row.status === INVENTORY_COUNT_STATUS.IN_REVIEW"
                type="warning"
                :loading="rowActing(row, 'reject')"
                :disabled="actingKey !== null"
                @click="handleReject(row)"
              >
                {{ t('inventoryCount.listTab.buttonReject') }}
              </el-button>
              <el-button
                v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
                type="danger"
                :disabled="actingKey !== null"
                @click="handleDelete(row)"
              >
                {{ t('inventoryCount.listTab.buttonDelete') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="counts"
        stripe
        :aria-label="t('inventoryCount.listTab.ariaLabelTable')"
      >
        <el-table-column
          prop="count_no"
          :label="t('inventoryCount.listTab.colCountNo')"
          width="160"
          fixed
        />
        <el-table-column
          prop="count_date"
          :label="t('inventoryCount.listTab.colCountDate')"
          width="120"
        />
        <el-table-column
          prop="warehouse_name"
          :label="t('inventoryCount.listTab.colWarehouse')"
          width="120"
        />
        <el-table-column
          prop="status"
          :label="t('inventoryCount.listTab.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <StatusTag :type="inventoryCountStatusTagType(row.status)" size="small">
              {{ t(inventoryCountStatusLabelKey(row.status)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          prop="created_by_name"
          :label="t('inventoryCount.listTab.colCreatedBy')"
          width="100"
        />
        <el-table-column
          prop="created_at"
          :label="t('inventoryCount.listTab.colCreatedAt')"
          width="160"
        />
        <el-table-column
          prop="completed_at"
          :label="t('inventoryCount.listTab.colCompletedAt')"
          width="160"
        />
        <el-table-column :label="t('inventoryCount.listTab.colAction')" width="200" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="emit('openDetail', row)">{{
              t('inventoryCount.listTab.buttonDetail')
            }}</el-button>
            <el-button
              v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
              type="primary"
              link
              size="small"
              @click="emit('openForm', 'edit', row)"
              >{{ t('inventoryCount.listTab.buttonEdit') }}</el-button
            >
            <el-button
              v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
              type="success"
              link
              size="small"
              :loading="rowActing(row, 'submit')"
              :disabled="actingKey !== null"
              @click="handleSubmit(row)"
              >{{ t('inventoryCount.listTab.buttonComplete') }}</el-button
            >
            <el-button
              v-if="row.status === INVENTORY_COUNT_STATUS.IN_REVIEW"
              type="success"
              link
              size="small"
              :loading="rowActing(row, 'approve')"
              :disabled="actingKey !== null"
              @click="handleApprove(row)"
              >{{ t('inventoryCount.listTab.buttonApprove') }}</el-button
            >
            <el-button
              v-if="row.status === INVENTORY_COUNT_STATUS.IN_REVIEW"
              type="warning"
              link
              size="small"
              :loading="rowActing(row, 'reject')"
              :disabled="actingKey !== null"
              @click="handleReject(row)"
              >{{ t('inventoryCount.listTab.buttonReject') }}</el-button
            >
            <el-button
              v-if="row.status === INVENTORY_COUNT_STATUS.PENDING"
              type="danger"
              link
              size="small"
              :loading="rowActing(row, 'delete')"
              :disabled="actingKey !== null"
              @click="handleDelete(row)"
              >{{ t('inventoryCount.listTab.buttonDelete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-wrapper">
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="t('inventoryCount.listTab.ariaLabelPagination')"
        />
      </div>
    </el-card>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { formatDateOnly, formatDateTime } from '@/utils';
import { isDialogDismissal } from '@/utils/monitor';
import StatusTag from '@/components/StatusTag.vue';
import { PERMISSIONS } from '@/constants/permissions';
import { reactive, ref, watch, computed, defineEmits } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Document, Clock, CircleCheck, DataAnalysis, Plus } from '@element-plus/icons-vue';
import {
  submitInventoryCount,
  approveInventoryCount,
  rejectInventoryCount,
  deleteInventoryCount,
  type InventoryCountEntity,
} from '@/api/inventory-count';
// ：接入 useTableApi，消除手写 counts/loading/total/fetchCounts 重复
import { useTableApi } from '@/composables/useTableApi';
import { logAuxLoadFailure } from '@/utils/logger';
import {
  INVENTORY_COUNT_STATUS,
  INVENTORY_COUNT_STATUSES,
  inventoryCountStatusLabelKey,
  inventoryCountStatusTagType,
} from '@/utils/inventory-count-status';
import { useBreakpoint } from '@/composables/useBreakpoint';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const emit = defineEmits<{
  openForm: [mode: 'create' | 'edit' | 'view', row: InventoryCountEntity | null];
  openDetail: [row: InventoryCountEntity];
}>();

// ：filterForm 仅保留筛选字段，分页字段由 useTableApi 管理
const filterForm = reactive({
  count_no: '',
  status: '',
});

const stats = reactive({
  total: 0,
  inReview: 0,
  completed: 0,
  difference: 0,
});

// ：useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
// 后端 list_counts 的信封是 ApiResponse<CountListResponse>，列表键为 `counts`
// （handlers/inventory_count_handler.rs），故钉住 listKey。
const {
  data: counts,
  loading,
  page,
  pageSize,
  total,
  refresh: fetchCounts,
  setQueryParam,
} = useTableApi<InventoryCountEntity>({
  url: '/inventory/counts',
  listKey: 'counts',
  onError: (err: unknown) => {
    logAuxLoadFailure(t('inventoryCount.listTab.messageFetchFailure'), err);
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(
        (err instanceof Error ? err.message : String(err)) ||
          t('inventoryCount.listTab.messageFetchFailure')
      );
    }
  },
});

// ：同步筛选条件到 useTableApi.queryParams 并刷新
const syncQueryParams = () => {
  setQueryParam('count_no', filterForm.count_no || undefined);
  setQueryParam('status', filterForm.status || undefined);
};

// ：watch counts 自动更新 stats 统计（原 fetchCounts 内的统计逻辑）
watch(counts, () => {
  stats.total = total.value;
  stats.inReview = counts.value.filter(c => c.status === INVENTORY_COUNT_STATUS.IN_REVIEW).length;
  stats.completed = counts.value.filter(c => c.status === INVENTORY_COUNT_STATUS.COMPLETED).length;
  stats.difference = counts.value.reduce((sum, c) => sum + c.variance_items, 0);
});

const handleQuery = () => {
  syncQueryParams();
  page.value = 1;
  fetchCounts();
};

// 行级动作在途标记（形如 `批次 id:动作`）：确认框与请求期间锁住整行按钮，
// 避免连点同一动作重复提交审核、或重复发出删除请求。
type RowAction = 'submit' | 'approve' | 'reject' | 'delete';
const actingKey = ref<string | null>(null);
const rowActing = (row: InventoryCountEntity, action: RowAction) =>
  actingKey.value === `${row.id}:${action}`;
const beginRowAction = (row: InventoryCountEntity, action: RowAction): boolean => {
  if (actingKey.value !== null) return false;
  actingKey.value = `${row.id}:${action}`;
  return true;
};
const endRowAction = () => {
  actingKey.value = null;
};
const handleReset = () => {
  filterForm.count_no = '';
  filterForm.status = '';
  handleQuery();
};

const handleSubmit = async (row: InventoryCountEntity) => {
  if (!beginRowAction(row, 'submit')) return;
  try {
    await ElMessageBox.confirm(
      t('inventoryCount.listTab.messageCompleteConfirm'),
      t('inventoryCount.listTab.titleCompleteConfirm'),
      { type: 'warning' }
    );
    await submitInventoryCount(row.id as number);
    ElMessage.success(t('inventoryCount.listTab.messageSuccess'));
    fetchCounts();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error((error as Error).message || t('inventoryCount.listTab.messageFailure'));
      }
    }
  } finally {
    endRowAction();
  }
};

const handleApprove = async (row: InventoryCountEntity) => {
  if (!beginRowAction(row, 'approve')) return;
  try {
    await ElMessageBox.confirm(
      t('inventoryCount.listTab.messageApproveConfirm'),
      t('inventoryCount.listTab.titleApproveConfirm'),
      { type: 'warning' }
    );
    await approveInventoryCount(row.id as number);
    ElMessage.success(t('inventoryCount.listTab.messageSuccess'));
    fetchCounts();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error((error as Error).message || t('inventoryCount.listTab.messageFailure'));
      }
    }
  } finally {
    endRowAction();
  }
};

const handleReject = async (row: InventoryCountEntity) => {
  if (!beginRowAction(row, 'reject')) return;
  try {
    await ElMessageBox.confirm(
      t('inventoryCount.listTab.messageRejectConfirm'),
      t('inventoryCount.listTab.titleRejectConfirm'),
      { type: 'warning' }
    );
    await rejectInventoryCount(row.id as number);
    ElMessage.success(t('inventoryCount.listTab.messageSuccess'));
    fetchCounts();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error((error as Error).message || t('inventoryCount.listTab.messageFailure'));
      }
    }
  } finally {
    endRowAction();
  }
};

const handleDelete = async (row: InventoryCountEntity) => {
  if (!beginRowAction(row, 'delete')) return;
  try {
    await ElMessageBox.confirm(
      t('inventoryCount.listTab.messageDeleteConfirm'),
      t('inventoryCount.listTab.titleDeleteConfirm'),
      { type: 'warning' }
    );
    await deleteInventoryCount(row.id as number);
    ElMessage.success(t('inventoryCount.listTab.messageSuccess'));
    fetchCounts();
  } catch (error) {
    if (!isDialogDismissal(error)) {
      if (!isGlobalErrorShown(error)) {
        ElMessage.error((error as Error).message || t('inventoryCount.listTab.messageFailure'));
      }
    }
  } finally {
    endRowAction();
  }
};

defineExpose({ fetchCounts });
</script>

<style scoped>
.stats-row {
  margin-bottom: 20px;
}
.stat-card {
  border-radius: 12px;
  transition: all 0.3s;
}
.stat-card:hover {
  transform: translateY(-4px);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
}
.stat-card.warning {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-warm-end) 0%,
    var(--bx-gradient-warm-start) 100%
  );
}
.stat-card.warning :deep(.stat-icon) {
  background: rgba(255, 255, 255, 0.2);
}
.stat-card.success {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-success-start) 0%,
    var(--bx-gradient-success-end) 100%
  );
}
.stat-card.success :deep(.stat-icon) {
  background: rgba(255, 255, 255, 0.2);
}
.stat-card.highlight {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-cool-start) 0%,
    var(--bx-gradient-cool-end) 100%
  );
}
.stat-card.highlight :deep(.stat-icon) {
  background: rgba(255, 255, 255, 0.2);
}
.stat-card.warning :deep(.stat-label),
.stat-card.warning :deep(.stat-value),
.stat-card.success :deep(.stat-label),
.stat-card.success :deep(.stat-value),
.stat-card.highlight :deep(.stat-label),
.stat-card.highlight :deep(.stat-value) {
  color: white;
}
:deep(.stat-content) {
  display: flex;
  align-items: center;
  gap: 16px;
}
:deep(.stat-icon) {
  width: 56px;
  height: 56px;
  border-radius: 12px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 28px;
  color: white;
  background: linear-gradient(135deg, var(--bx-gradient-start) 0%, var(--bx-gradient-end) 100%);
}
:deep(.stat-icon.total-icon) {
  background: linear-gradient(
    135deg,
    var(--bx-gradient-cool-start) 0%,
    var(--bx-gradient-cool-end) 100%
  );
}
:deep(.stat-icon.pending-icon),
:deep(.stat-icon.approved-icon),
:deep(.stat-icon.diff-icon) {
  background: rgba(255, 255, 255, 0.2);
}
:deep(.stat-info) {
  flex: 1;
}
:deep(.stat-label) {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 4px;
}
:deep(.stat-value) {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
  line-height: 1.2;
}
.filter-card {
  margin-bottom: 20px;
}
.table-card {
  margin-bottom: 20px;
}
.pagination-wrapper {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
}

.count-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.count-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.count-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.count-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.count-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.count-mobile .field-emphasis dd {
  font-weight: 500;
}

.count-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.count-mobile .card-actions .el-button {
  margin: 0;
}
</style>
