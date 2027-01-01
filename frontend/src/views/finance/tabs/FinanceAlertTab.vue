<!--
  FinanceAlertTab.vue - 财务预警 Tab
  后端 finance_alert 5 端点此前前端零调用（体检台账 A 类半成品），本组件接线：
  列表 / 详情字段展示 / 确认 / 解决 / 触发扫描。
  API 层见 api/finance-alert.ts（AlertInfo 20 字段按后端 DTO 声明）。
-->
<template>
  <div class="alert-tab">
    <div class="page-header">
      <h2 class="page-title">{{ t('finance.alertTab.pageTitle') }}</h2>
      <div class="header-actions">
        <el-button v-permission="PERMISSIONS.FINANCE_ALERT_READ" @click="fetchAlerts">
          <el-icon><Refresh /></el-icon>
          {{ t('finance.alertTab.buttonRefresh') }}
        </el-button>
        <el-button
          v-permission="PERMISSIONS.FINANCE_ALERT_CREATE"
          type="primary"
          :loading="scanning"
          @click="handleScan"
        >
          {{ t('finance.alertTab.buttonScan') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover" class="filter-card">
      <el-form :inline="true" :model="filters">
        <el-form-item :label="t('finance.alertTab.filterAlertType')">
          <el-select v-model="filters.alert_type" clearable @change="fetchAlerts">
            <el-option :label="t('finance.alertTab.filterAll')" value="" />
            <el-option
              v-for="opt in alertTypeOptions"
              :key="opt.value"
              :label="t(opt.labelKey)"
              :value="opt.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('finance.alertTab.filterAlertLevel')">
          <el-select v-model="filters.alert_level" clearable @change="fetchAlerts">
            <el-option :label="t('finance.alertTab.filterAll')" value="" />
            <el-option
              v-for="opt in alertLevelOptions"
              :key="opt.value"
              :label="t(opt.labelKey)"
              :value="opt.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('finance.alertTab.filterStatus')">
          <el-select v-model="filters.status" clearable @change="fetchAlerts">
            <el-option :label="t('finance.alertTab.filterAll')" value="" />
            <el-option
              v-for="opt in alertStatusOptions"
              :key="opt.value"
              :label="t(opt.labelKey)"
              :value="opt.value"
            />
          </el-select>
        </el-form-item>
      </el-form>
    </el-card>

    <el-card shadow="hover">
      <!-- 手机端：单列卡片 -->
      <section v-if="isPhone" v-loading="loading" class="alert-mobile">
        <ul class="card-list" :aria-label="t('finance.alertTab.ariaLabel')">
          <li v-for="(row, index) in alerts" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('finance.alertTab.columnTitle') }}</dt>
                <dd>{{ row.title }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnAlertNo') }}</dt>
                <dd>{{ row.alert_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnAlertType') }}</dt>
                <dd>{{ t(financeAlertTypeLabelKey(row.alert_type)) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnAlertLevel') }}</dt>
                <dd>
                  <StatusTag :type="financeAlertLevelTagType(row.alert_level)" size="small">
                    {{ t(financeAlertLevelLabelKey(row.alert_level)) }}
                  </StatusTag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnTargetModule') }}</dt>
                <dd>{{ row.target_module || '—' }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnThreshold') }}</dt>
                <dd>{{ thresholdText(row) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnActual') }}</dt>
                <dd>{{ actualText(row) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnStatus') }}</dt>
                <dd>
                  <StatusTag :color-key="financeAlertStatusColor(row.status)" size="small">
                    {{ t(financeAlertStatusLabelKey(row.status)) }}
                  </StatusTag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnTriggeredAt') }}</dt>
                <dd>{{ row.triggered_at }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('finance.alertTab.columnAction') }}</dt>
                <dd class="card-actions">
                  <el-button
                    v-if="canAcknowledge(row)"
                    v-permission="PERMISSIONS.FINANCE_ALERT_CREATE"
                    size="small"
                    @click="handleAcknowledge(row)"
                  >
                    {{ t('finance.alertTab.buttonAcknowledge') }}
                  </el-button>
                  <el-button
                    v-if="canResolve(row)"
                    v-permission="PERMISSIONS.FINANCE_ALERT_CREATE"
                    size="small"
                    type="primary"
                    @click="openResolveDialog(row)"
                  >
                    {{ t('finance.alertTab.buttonResolve') }}
                  </el-button>
                </dd>
              </div>
            </dl>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="alerts"
        border
        stripe
        :aria-label="t('finance.alertTab.ariaLabel')"
      >
        <el-table-column
          prop="alert_no"
          :label="t('finance.alertTab.columnAlertNo')"
          width="160"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            <el-button
              v-permission="PERMISSIONS.FINANCE_ALERT_READ"
              link
              type="primary"
              @click="openDetail(row)"
            >
              {{ row.alert_no }}
            </el-button>
          </template>
        </el-table-column>
        <el-table-column
          prop="alert_type"
          :label="t('finance.alertTab.columnAlertType')"
          width="150"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            {{ t(financeAlertTypeLabelKey(row.alert_type)) }}
          </template>
        </el-table-column>
        <el-table-column
          prop="alert_level"
          :label="t('finance.alertTab.columnAlertLevel')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <StatusTag :type="financeAlertLevelTagType(row.alert_level)" size="small">
              {{ t(financeAlertLevelLabelKey(row.alert_level)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          prop="title"
          :label="t('finance.alertTab.columnTitle')"
          min-width="180"
          show-overflow-tooltip
        />
        <el-table-column
          prop="content"
          :label="t('finance.alertTab.columnContent')"
          min-width="220"
          show-overflow-tooltip
        />
        <el-table-column
          prop="target_module"
          :label="t('finance.alertTab.columnTargetModule')"
          width="130"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.target_module || '—' }}</template>
        </el-table-column>
        <el-table-column
          prop="threshold_value"
          :label="t('finance.alertTab.columnThreshold')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ thresholdText(row) }}</template>
        </el-table-column>
        <el-table-column
          prop="actual_value"
          :label="t('finance.alertTab.columnActual')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ actualText(row) }}</template>
        </el-table-column>
        <el-table-column
          prop="triggered_at"
          :label="t('finance.alertTab.columnTriggeredAt')"
          width="180"
          align="center"
        />
        <el-table-column
          prop="status"
          :label="t('finance.alertTab.columnStatus')"
          width="110"
          align="center"
        >
          <template #default="{ row }">
            <StatusTag :color-key="financeAlertStatusColor(row.status)" size="small">
              {{ t(financeAlertStatusLabelKey(row.status)) }}
            </StatusTag>
          </template>
        </el-table-column>
        <el-table-column
          :label="t('finance.alertTab.columnAction')"
          width="180"
          align="center"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              v-if="canAcknowledge(row)"
              v-permission="PERMISSIONS.FINANCE_ALERT_CREATE"
              size="small"
              @click="handleAcknowledge(row)"
            >
              {{ t('finance.alertTab.buttonAcknowledge') }}
            </el-button>
            <el-button
              v-if="canResolve(row)"
              v-permission="PERMISSIONS.FINANCE_ALERT_CREATE"
              size="small"
              type="primary"
              @click="openResolveDialog(row)"
            >
              {{ t('finance.alertTab.buttonResolve') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-drawer v-model="detailVisible" :title="t('finance.alertTab.detailTitle')" size="520px">
      <div v-loading="detailLoading">
        <dl v-if="detail" class="detail-list">
          <div class="field">
            <dt>{{ t('finance.alertTab.columnAlertNo') }}</dt>
            <dd>{{ detail.alert_no }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnAlertType') }}</dt>
            <dd>{{ t(financeAlertTypeLabelKey(detail.alert_type)) }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnAlertLevel') }}</dt>
            <dd>
              <StatusTag :type="financeAlertLevelTagType(detail.alert_level)" size="small">
                {{ t(financeAlertLevelLabelKey(detail.alert_level)) }}
              </StatusTag>
            </dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnStatus') }}</dt>
            <dd>
              <StatusTag :color-key="financeAlertStatusColor(detail.status)" size="small">
                {{ t(financeAlertStatusLabelKey(detail.status)) }}
              </StatusTag>
            </dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnTitle') }}</dt>
            <dd>{{ detail.title }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnContent') }}</dt>
            <dd>{{ detail.content }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnTargetModule') }}</dt>
            <dd>{{ detail.target_module || '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnTargetId') }}</dt>
            <dd>{{ detail.target_id ?? '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnThreshold') }}</dt>
            <dd>{{ thresholdText(detail) }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnActual') }}</dt>
            <dd>{{ actualText(detail) }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnTriggeredAt') }}</dt>
            <dd>{{ detail.triggered_at }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnAcknowledgedAt') }}</dt>
            <dd>{{ detail.acknowledged_at || '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnResolvedAt') }}</dt>
            <dd>{{ detail.resolved_at || '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnResolveNote') }}</dt>
            <dd>{{ detail.resolve_note || '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnRemark') }}</dt>
            <dd>{{ detail.remark || '—' }}</dd>
          </div>
          <div class="field">
            <dt>{{ t('finance.alertTab.columnCreatedAt') }}</dt>
            <dd>{{ formatDateTime(detail.created_at) }}</dd>
          </div>
        </dl>
      </div>
    </el-drawer>

    <el-dialog
      v-model="resolveDialogVisible"
      :title="t('finance.alertTab.resolveDialogTitle')"
      width="480px"
    >
      <el-form :model="resolveForm">
        <el-form-item :label="t('finance.alertTab.resolveNoteLabel')" required>
          <el-input
            v-model="resolveForm.resolve_note"
            type="textarea"
            :rows="3"
            :placeholder="t('finance.alertTab.resolveNotePlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="resolveDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="resolving" @click="handleResolve">
          {{ t('finance.alertTab.buttonResolve') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, onMounted, reactive, ref } from 'vue';
import StatusTag from '@/components/StatusTag.vue';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { Refresh } from '@element-plus/icons-vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { PERMISSIONS } from '@/constants/permissions';
import { isDialogDismissal } from '@/utils/monitor';
import { logger } from '@/utils/logger';
import { formatDateTime } from '@/utils';
import {
  FINANCE_ALERT_LEVELS,
  FINANCE_ALERT_LEVEL_LABEL_KEYS,
  FINANCE_ALERT_STATUS,
  FINANCE_ALERT_STATUSES,
  FINANCE_ALERT_STATUS_LABEL_KEYS,
  FINANCE_ALERT_TYPES,
  FINANCE_ALERT_TYPE_LABEL_KEYS,
  financeAlertLevelLabelKey,
  financeAlertLevelTagType,
  financeAlertStatusLabelKey,
  financeAlertTypeLabelKey,
  financeAlertStatusColor,
} from '@/utils/finance-alert-status';
import {
  acknowledgeFinanceAlert,
  getFinanceAlert,
  getFinanceAlertList,
  resolveFinanceAlert,
  triggerFinanceAlertScan,
  type FinanceAlert,
  type FinanceAlertQuery,
} from '@/api/finance-alert';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const alerts = ref<FinanceAlert[]>([]);
const loading = ref(false);
const scanning = ref(false);
const resolving = ref(false);
const resolveDialogVisible = ref(false);
const currentAlert = ref<FinanceAlert | null>(null);
const resolveForm = reactive({ resolve_note: '' });
const detailVisible = ref(false);
const detailLoading = ref(false);
const detail = ref<FinanceAlert | null>(null);

// 筛选条件：空串由 request.ts serializeParams 剔除，不发给后端。
const filters = reactive<FinanceAlertQuery>({
  alert_type: '',
  alert_level: '',
  status: '',
});

const fetchAlerts = async () => {
  loading.value = true;
  try {
    const res = await getFinanceAlertList({
      alert_type: filters.alert_type || undefined,
      alert_level: filters.alert_level || undefined,
      status: filters.status || undefined,
      page: 1,
      page_size: 100,
    });
    alerts.value = res.data.items;
  } catch (e) {
    logger.error(t('finance.alertTab.fetchListFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('finance.alertTab.fetchListFailed'));
    }
  } finally {
    loading.value = false;
  }
};

// 筛选下拉取值来自词表常量，提交值与后端 Column::eq 的匹配值同源。
const alertTypeOptions = FINANCE_ALERT_TYPES.map(value => ({
  value,
  labelKey: FINANCE_ALERT_TYPE_LABEL_KEYS[value],
}));
const alertLevelOptions = FINANCE_ALERT_LEVELS.map(value => ({
  value,
  labelKey: FINANCE_ALERT_LEVEL_LABEL_KEYS[value],
}));
const alertStatusOptions = FINANCE_ALERT_STATUSES.map(value => ({
  value,
  labelKey: FINANCE_ALERT_STATUS_LABEL_KEYS[value],
}));

// 状态机门槛（与 services/finance_alert_service.rs 的校验逐字一致）：
// acknowledge 仅接受 active；resolve 仅接受 acknowledged。
const canAcknowledge = (row: FinanceAlert) => row.status === FINANCE_ALERT_STATUS.ACTIVE;
const canResolve = (row: FinanceAlert) => row.status === FINANCE_ALERT_STATUS.ACKNOWLEDGED;

/** 阈值/实际值为后端 Option<Decimal> 出参的十进制字符串，带 value_unit 时拼接单位；null 渲染占位 */
const measureText = (value: string | null, unit: string | null) => {
  if (value == null) return '—';
  return unit ? `${value} ${unit}` : value;
};
const thresholdText = (row: FinanceAlert) => measureText(row.threshold_value, row.value_unit);
const actualText = (row: FinanceAlert) => measureText(row.actual_value, row.value_unit);

const handleScan = async () => {
  scanning.value = true;
  try {
    await triggerFinanceAlertScan();
    ElMessage.success(t('finance.alertTab.scanSuccess'));
    await fetchAlerts();
  } catch (e) {
    logger.error(t('finance.alertTab.scanFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('finance.alertTab.scanFailed'));
    }
  } finally {
    scanning.value = false;
  }
};

const handleAcknowledge = async (row: FinanceAlert) => {
  try {
    await ElMessageBox.confirm(t('finance.alertTab.confirmAcknowledge'), t('common.confirm'), {
      type: 'warning',
    });
    await acknowledgeFinanceAlert(row.id);
    ElMessage.success(t('finance.alertTab.acknowledgeSuccess'));
    await fetchAlerts();
  } catch (e) {
    if (!isDialogDismissal(e)) {
      logger.error(t('finance.alertTab.acknowledgeFailed'), e);
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(t('finance.alertTab.acknowledgeFailed'));
      }
    }
  }
};

/** 详情走后端单条读回（GET /finance-alerts/{id}），不复用列表行凑字段 */
const openDetail = async (row: FinanceAlert) => {
  detail.value = null;
  detailVisible.value = true;
  detailLoading.value = true;
  try {
    const res = await getFinanceAlert(row.id);
    detail.value = res.data;
  } catch (e) {
    logger.error(t('finance.alertTab.fetchDetailFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('finance.alertTab.fetchDetailFailed'));
    }
    detailVisible.value = false;
  } finally {
    detailLoading.value = false;
  }
};

const openResolveDialog = (row: FinanceAlert) => {
  currentAlert.value = row;
  resolveForm.resolve_note = '';
  resolveDialogVisible.value = true;
};

const handleResolve = async () => {
  if (!currentAlert.value) return;
  if (!resolveForm.resolve_note.trim()) {
    ElMessage.error(t('finance.alertTab.resolveNoteRequired'));
    return;
  }
  resolving.value = true;
  try {
    await resolveFinanceAlert(currentAlert.value.id, {
      resolve_note: resolveForm.resolve_note,
    });
    ElMessage.success(t('finance.alertTab.resolveSuccess'));
    resolveDialogVisible.value = false;
    await fetchAlerts();
  } catch (e) {
    logger.error(t('finance.alertTab.resolveFailed'), e);
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(t('finance.alertTab.resolveFailed'));
    }
  } finally {
    resolving.value = false;
  }
};

onMounted(() => {
  fetchAlerts();
});
</script>

<style scoped>
.alert-tab {
  padding: 0;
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
.header-actions {
  display: flex;
  gap: 8px;
}
.filter-card {
  margin-bottom: 20px;
}
.alert-mobile .card-list {
  list-style: none;
  padding: 0;
  margin: 0;
}
.alert-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}
.alert-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}
.alert-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}
.alert-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}
.alert-mobile .field-emphasis dd {
  font-weight: 500;
}
.alert-mobile .card-actions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
}
</style>
