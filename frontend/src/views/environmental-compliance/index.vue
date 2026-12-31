<template>
  <div class="env-compliance-page">
    <el-card shadow="never">
      <el-tabs v-model="activeTab">
        <el-tab-pane :label="t('environmentalCompliance.page.tabPermits')" name="permits">
          <div class="toolbar mb">
            <el-button type="primary" @click="openCreatePermit">{{
              t('environmentalCompliance.page.createPermit')
            }}</el-button>
            <el-button plain @click="loadPermits">{{
              t('environmentalCompliance.page.refresh')
            }}</el-button>
          </div>
          <el-table v-loading="permitLoading" :data="permits" border>
            <el-table-column prop="id" label="ID" width="70" />
            <el-table-column
              prop="permit_no"
              :label="t('environmentalCompliance.page.colPermitNo')"
              min-width="150"
            />
            <el-table-column
              prop="permit_type"
              :label="t('environmentalCompliance.page.colType')"
              width="110"
            />
            <el-table-column
              prop="permit_category"
              :label="t('environmentalCompliance.page.colCategory')"
              width="110"
            >
              <template #default="{ row }">{{ row.permit_category || '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="issue_date"
              :label="t('environmentalCompliance.page.colIssueDate')"
              width="110"
            />
            <el-table-column
              prop="expiry_date"
              :label="t('environmentalCompliance.page.colExpiryDate')"
              width="110"
            />
            <el-table-column
              prop="issuing_authority"
              :label="t('environmentalCompliance.page.colIssuingAuthority')"
              min-width="130"
            />
            <el-table-column
              prop="permitted_capacity"
              :label="t('environmentalCompliance.page.colPermittedCapacity')"
              width="100"
            >
              <template #default="{ row }">{{ row.permitted_capacity ?? '-' }}</template>
            </el-table-column>
            <el-table-column
              prop="status"
              :label="t('environmentalCompliance.page.colStatus')"
              width="100"
            >
              <template #default="{ row }">
                <el-tag :type="row.status === 'active' ? 'success' : 'info'">{{
                  $t(statusLabelKey(row.status))
                }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column
              :label="t('environmentalCompliance.page.colActions')"
              width="110"
              :fixed="isPhone ? false : 'right'"
            >
              <template #default="{ row }">
                <el-button
                  v-if="row.status === 'active'"
                  link
                  type="danger"
                  size="small"
                  @click="handleRevoke(row)"
                  >{{ t('environmentalCompliance.page.revoke') }}</el-button
                >
              </template>
            </el-table-column>
          </el-table>
        </el-tab-pane>

        <el-tab-pane :label="t('environmentalCompliance.page.tabMonitoring')" name="monitoring">
          <div class="toolbar mb">
            <el-button type="primary" @click="openCreateRecord">{{
              t('environmentalCompliance.page.createRecord')
            }}</el-button>
            <el-button plain @click="loadRecords">{{
              t('environmentalCompliance.page.refresh')
            }}</el-button>
            <el-button type="warning" plain :loading="scanLoading" @click="handleScanAlerts">
              {{ t('environmentalCompliance.page.scanExceedance') }}
            </el-button>
          </div>
          <el-table v-loading="recordLoading" :data="records" border>
            <el-table-column prop="id" label="ID" width="70" />
            <el-table-column
              prop="monitoring_type"
              :label="t('environmentalCompliance.page.colMonitoringType')"
              width="110"
            />
            <el-table-column
              prop="monitoring_point"
              :label="t('environmentalCompliance.page.colMonitoringPoint')"
              min-width="120"
            />
            <el-table-column
              prop="pollutant_name"
              :label="t('environmentalCompliance.page.colPollutant')"
              min-width="120"
            />
            <el-table-column
              prop="measured_value"
              :label="t('environmentalCompliance.page.colMeasuredValue')"
              width="100"
            />
            <el-table-column
              prop="unit"
              :label="t('environmentalCompliance.page.colUnit')"
              width="80"
            />
            <el-table-column
              prop="limit_value"
              :label="t('environmentalCompliance.page.colLimitValue')"
              width="100"
            />
            <el-table-column
              :label="t('environmentalCompliance.page.colExceeding')"
              width="100"
              align="center"
            >
              <template #default="{ row }">
                <el-tag v-if="row.is_exceeding" type="danger">{{
                  t('environmentalCompliance.page.exceeding')
                }}</el-tag>
                <el-tag v-else type="success">{{
                  t('environmentalCompliance.page.normal')
                }}</el-tag>
              </template>
            </el-table-column>
            <el-table-column
              prop="monitoring_time"
              :label="t('environmentalCompliance.page.colMonitoringTime')"
              min-width="160"
            />
          </el-table>
        </el-tab-pane>
      </el-tabs>
    </el-card>

    <el-dialog
      v-model="permitDialogVisible"
      :title="t('environmentalCompliance.page.permitDialogTitle')"
      width="560"
    >
      <el-form :model="permitForm" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('environmentalCompliance.page.colPermitNo')" required>
          <el-input v-model="permitForm.permit_no" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colType')" required>
          <el-select v-model="permitForm.permit_type" class="w-full">
            <el-option
              :label="t('environmentalCompliance.page.optionWastewater')"
              value="wastewater"
            />
            <el-option
              :label="t('environmentalCompliance.page.optionExhaustGas')"
              value="exhaust_gas"
            />
            <el-option :label="t('environmentalCompliance.page.optionNoise')" value="noise" />
            <el-option
              :label="t('environmentalCompliance.page.optionSolidWaste')"
              value="solid_waste"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colCategory')">
          <el-input
            v-model="permitForm.permit_category"
            :placeholder="t('environmentalCompliance.page.categoryPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colIssueDate')" required>
          <el-input v-model="permitForm.issue_date" placeholder="2026-01-01" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colExpiryDate')" required>
          <el-input v-model="permitForm.expiry_date" placeholder="2030-12-31" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colIssuingAuthority')" required>
          <el-input v-model="permitForm.issuing_authority" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colPermittedCapacity')">
          <el-input v-model="permitCapacityField.text" @blur="permitCapacityField.normalize()" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colCapacityUnit')">
          <el-input
            v-model="permitForm.capacity_unit"
            :placeholder="t('environmentalCompliance.page.capacityUnitPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colRemark')"
          ><el-input v-model="permitForm.remarks" type="textarea" :rows="2"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="permitDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="permitSaving" @click="handleSavePermit">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="recordDialogVisible"
      :title="t('environmentalCompliance.page.recordDialogTitle')"
      width="560"
    >
      <el-form :model="recordForm" label-width="110px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('environmentalCompliance.page.colMonitoringType')" required>
          <el-select v-model="recordForm.monitoring_type" class="w-full">
            <el-option
              :label="t('environmentalCompliance.page.optionWastewater')"
              value="wastewater"
            />
            <el-option
              :label="t('environmentalCompliance.page.optionExhaustGas')"
              value="exhaust_gas"
            />
            <el-option :label="t('environmentalCompliance.page.optionNoise')" value="noise" />
            <el-option :label="t('environmentalCompliance.page.optionSoil')" value="soil" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colMonitoringPoint')" required>
          <el-input v-model="recordForm.monitoring_point" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colPollutant')" required>
          <el-input v-model="recordForm.pollutant_name" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colMeasuredValue')" required>
          <el-input v-model="measuredValueField.text" @blur="measuredValueField.normalize()" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colUnit')" required>
          <el-input
            v-model="recordForm.unit"
            :placeholder="t('environmentalCompliance.page.unitPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colLimitValue')" required>
          <el-input v-model="limitValueField.text" @blur="limitValueField.normalize()" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colMonitoringTime')" required>
          <el-input v-model="recordForm.monitoring_time" placeholder="2026-01-01T08:00:00Z" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colMonitoringMethod')">
          <el-input v-model="recordForm.monitoring_method" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colEquipmentId')">
          <el-input v-model="equipmentIdField.text" @blur="equipmentIdField.normalize()" />
        </el-form-item>
        <el-form-item :label="t('environmentalCompliance.page.colRemark')"
          ><el-input v-model="recordForm.remarks" type="textarea" :rows="2"
        /></el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="recordDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="recordSaving" @click="handleSaveRecord">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { statusLabelKey } from '@/utils/status-display';
import { computed, reactive, ref, toRef, onMounted } from 'vue';
import { useI18n } from 'vue-i18n';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { useNumberField, validateNumberValue } from '@/composables/useNumberField';
import {
  getPollutionPermitList,
  createPollutionPermit,
  revokePollutionPermit,
  getPollutantMonitoringRecordList,
  createPollutantMonitoringRecord,
  scanExceedanceAlerts,
  type PollutantMonitoringRecord,
} from '@/api/compliance';
const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const activeTab = ref('permits');

// ===== 排污许可证 =====
const permits = ref<Array<Record<string, unknown>>>([]);
const permitLoading = ref(false);
const permitDialogVisible = ref(false);
const permitSaving = ref(false);
const permitForm = reactive({
  permit_no: '',
  permit_type: 'wastewater',
  permit_category: '',
  issue_date: '',
  expiry_date: '',
  issuing_authority: '',
  permitted_capacity: undefined as number | undefined,
  capacity_unit: '',
  remarks: '',
});

// 数值手输桥 范围与精度由单源校验器裁决（全项目禁步进控件）
const permitCapacityField = useNumberField(
  toRef(permitForm, 'permitted_capacity'),
  { label: t('environmentalCompliance.page.colPermittedCapacity'), min: 0, precision: 2 },
  'undefined'
);

async function loadPermits() {
  permitLoading.value = true;
  try {
    const res = await getPollutionPermitList({ page: 1, page_size: 50 });
    permits.value = (res.data?.items ?? []) as Array<Record<string, unknown>>;
  } catch (e: unknown) {
    logAuxLoadFailure(t('environmentalCompliance.page.logPermitsFailed'), e);
  } finally {
    permitLoading.value = false;
  }
}

const openCreatePermit = () => {
  Object.assign(permitForm, {
    permit_no: '',
    permit_type: 'wastewater',
    permit_category: '',
    issue_date: '',
    expiry_date: '',
    issuing_authority: '',
    permitted_capacity: undefined,
    capacity_unit: '',
    remarks: '',
  });
  permitDialogVisible.value = true;
};

const handleSavePermit = async () => {
  if (
    !permitForm.permit_no ||
    !permitForm.issue_date ||
    !permitForm.expiry_date ||
    !permitForm.issuing_authority
  ) {
    msg.warning('legacyNotice112');
    return;
  }
  permitSaving.value = true;
  try {
    await createPollutionPermit({
      permit_no: permitForm.permit_no,
      permit_type: permitForm.permit_type,
      permit_category: permitForm.permit_category || undefined,
      issue_date: permitForm.issue_date,
      expiry_date: permitForm.expiry_date,
      issuing_authority: permitForm.issuing_authority,
      permitted_capacity: permitForm.permitted_capacity ?? undefined,
      capacity_unit: permitForm.capacity_unit || undefined,
      remarks: permitForm.remarks || undefined,
    });
    msg.success('legacyNotice92');
    permitDialogVisible.value = false;
    await loadPermits();
  } finally {
    permitSaving.value = false;
  }
};

const handleRevoke = async (row: Record<string, unknown>) => {
  try {
    await ElMessageBox.confirm(
      t('environmentalCompliance.revokeConfirm', { permitNo: row.permit_no }),
      t('environmentalCompliance.revokeTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('environmentalCompliance.handleRevoke', error);
  }
  try {
    await revokePollutionPermit(row.id as number);
    msg.success('legacyNotice59');
    await loadPermits();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('common.message.operationFailed'));
    }
  }
};

// ===== 污染物监测 =====
const records = ref<PollutantMonitoringRecord[]>([]);
const recordLoading = ref(false);
const recordDialogVisible = ref(false);
const recordSaving = ref(false);
const scanLoading = ref(false);
const recordForm = reactive({
  monitoring_type: 'wastewater',
  monitoring_point: '',
  pollutant_name: '',
  measured_value: 0,
  unit: 'mg/L',
  limit_value: 0,
  monitoring_time: '',
  monitoring_method: '',
  equipment_id: undefined as number | undefined,
  remarks: '',
});

const measuredValueSpec = {
  label: t('environmentalCompliance.page.colMeasuredValue'),
  required: true,
  min: 0,
  precision: 3,
} as const;
const limitValueSpec = {
  label: t('environmentalCompliance.page.colLimitValue'),
  required: true,
  min: 0,
  precision: 3,
} as const;
const equipmentIdSpec = {
  label: t('environmentalCompliance.page.colEquipmentId'),
  min: 1,
  precision: 0,
} as const;
const measuredValueField = useNumberField(toRef(recordForm, 'measured_value'), measuredValueSpec);
const limitValueField = useNumberField(toRef(recordForm, 'limit_value'), limitValueSpec);
const equipmentIdField = useNumberField(
  toRef(recordForm, 'equipment_id'),
  equipmentIdSpec,
  'undefined'
);

async function loadRecords() {
  recordLoading.value = true;
  try {
    const res = await getPollutantMonitoringRecordList({ page: 1, page_size: 50 });
    records.value = res.data?.items ?? [];
  } catch (e: unknown) {
    logAuxLoadFailure(t('environmentalCompliance.page.logRecordsFailed'), e);
  } finally {
    recordLoading.value = false;
  }
}

const openCreateRecord = () => {
  Object.assign(recordForm, {
    monitoring_type: 'wastewater',
    monitoring_point: '',
    pollutant_name: '',
    measured_value: 0,
    unit: 'mg/L',
    limit_value: 0,
    monitoring_time: '',
    monitoring_method: '',
    equipment_id: undefined,
    remarks: '',
  });
  recordDialogVisible.value = true;
};

const handleSaveRecord = async () => {
  if (!recordForm.monitoring_point || !recordForm.pollutant_name || !recordForm.monitoring_time) {
    msg.warning('legacyNotice111');
    return;
  }
  const valueInvalid =
    validateNumberValue(recordForm.measured_value, measuredValueSpec) ??
    validateNumberValue(recordForm.limit_value, limitValueSpec) ??
    validateNumberValue(recordForm.equipment_id, equipmentIdSpec);
  if (valueInvalid) {
    ElMessage.warning(valueInvalid);
    return;
  }
  recordSaving.value = true;
  try {
    await createPollutantMonitoringRecord({
      monitoring_type: recordForm.monitoring_type,
      monitoring_point: recordForm.monitoring_point,
      pollutant_name: recordForm.pollutant_name,
      measured_value: recordForm.measured_value,
      unit: recordForm.unit,
      limit_value: recordForm.limit_value,
      monitoring_time: recordForm.monitoring_time,
      monitoring_method: recordForm.monitoring_method || undefined,
      equipment_id: recordForm.equipment_id ?? undefined,
      remarks: recordForm.remarks || undefined,
    });
    msg.success('legacyNotice84');
    recordDialogVisible.value = false;
    await loadRecords();
  } finally {
    recordSaving.value = false;
  }
};

const handleScanAlerts = async () => {
  scanLoading.value = true;
  try {
    const res = await scanExceedanceAlerts();
    const d = res.data as { total?: number; alerts?: unknown[] } | undefined;
    const total = d?.total ?? (Array.isArray(d) ? d.length : 0);
    ElMessage.warning(
      total > 0
        ? t('environmentalCompliance.page.exceedanceFound', { total })
        : t('environmentalCompliance.page.noExceedance')
    );
    await loadRecords();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('common.message.operationFailed'));
    }
  } finally {
    scanLoading.value = false;
  }
};

onMounted(() => {
  loadPermits();
  loadRecords();
});
</script>

<style scoped>
.mb {
  margin-bottom: 12px;
}
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.w-full {
  width: 100%;
}
</style>
