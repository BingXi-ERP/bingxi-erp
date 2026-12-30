<template>
  <section v-if="task" class="task-context" :aria-label="t('bpm.approval.context.ariaLabel')">
    <el-descriptions :column="1" border size="small">
      <el-descriptions-item :label="t('bpm.approval.context.applicant')">
        {{ task.applicant_name }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.businessType')">
        {{ businessTypeLabel }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.businessNo')">
        {{ task.business_no === null ? t('bpm.approval.context.unavailable') : task.business_no }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.amount')">
        {{
          task.document_amount === null
            ? t('bpm.approval.context.notApplicable')
            : task.document_amount
        }}
        {{ task.document_currency }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.taskNo')">
        {{ task.task_no }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.instanceNo')">
        {{ task.instance_no }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.docTitle')">
        {{ task.instance_title }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.approver')">
        {{
          task.current_approvers === null
            ? t('bpm.approval.context.noPendingApprover')
            : task.current_approvers.join(', ')
        }}
      </el-descriptions-item>
      <el-descriptions-item :label="t('bpm.approval.context.details')">
        <div v-if="detailRows.length > 0" class="detail-rows">
          <div v-for="row in detailRows" :key="row.key" class="detail-row">
            <span class="detail-label">{{ row.label }}</span>
            <pre class="detail-value">{{ row.value }}</pre>
          </div>
        </div>
        <span v-else>{{ t('bpm.approval.context.noSnapshot') }}</span>
      </el-descriptions-item>
    </el-descriptions>

    <h3>{{ t('bpm.approval.context.lineItems') }}</h3>
    <el-table
      v-if="task.document_items !== null"
      :data="task.document_items"
      border
      size="small"
      :aria-label="t('bpm.approval.context.lineItems')"
    >
      <el-table-column
        prop="product_name"
        :label="t('bpm.approval.context.productName')"
        min-width="140"
      />
      <el-table-column
        prop="specification"
        :label="t('bpm.approval.context.specification')"
        min-width="120"
      />
      <el-table-column
        prop="quantity"
        :label="t('bpm.approval.context.quantity')"
        min-width="100"
      />
      <el-table-column prop="unit" :label="t('bpm.approval.context.unit')" width="80" />
      <el-table-column
        prop="unit_price"
        :label="t('bpm.approval.context.unitPrice')"
        min-width="100"
      />
      <el-table-column prop="amount" :label="t('bpm.approval.context.amount')" min-width="110" />
    </el-table>
    <el-empty v-else :description="t('bpm.approval.context.noLineItems')" :image-size="48" />

    <h3>{{ t('bpm.approval.context.history') }}</h3>
    <el-table
      v-if="task.approval_history !== null"
      :data="task.approval_history"
      row-key="id"
      border
      size="small"
      :aria-label="t('bpm.approval.context.history')"
    >
      <el-table-column
        prop="node_name"
        :label="t('bpm.approval.approvalDialog.taskName')"
        min-width="120"
      />
      <el-table-column :label="t('bpm.approval.context.historyStatus')" width="110">
        <template #default="{ row }">{{ historyStatusLabel(row.status) }}</template>
      </el-table-column>
      <el-table-column
        prop="handler_name"
        :label="t('bpm.approval.context.handler')"
        min-width="100"
      />
      <el-table-column :label="t('bpm.approval.context.handledAt')" min-width="170">
        <template #default="{ row }">{{ formatDateTime(row.handled_at) }}</template>
      </el-table-column>
      <el-table-column
        prop="approval_opinion"
        :label="t('bpm.approval.chainDialog.comment')"
        min-width="160"
      />
      <el-table-column prop="remarks" :label="t('bpm.approval.context.remarks')" min-width="160" />
    </el-table>
    <el-empty v-else :description="t('bpm.approval.context.noHistory')" :image-size="48" />
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { ApprovalTask } from '@/api/bpm-enhanced';
import { formatDateTime, TASK_STATUSES } from '../composables/bpmApFmts';

const { t } = useI18n({ useScope: 'global' });
const props = defineProps<{ task: ApprovalTask | null }>();

const BUSINESS_TYPE_KEYS: Record<string, string> = {
  quotation: 'bpm.approval.context.quotation',
  production_order: 'bpm.approval.context.productionOrder',
};
const businessTypeLabel = computed(() => {
  const token = props.task?.business_type;
  if (token == null) return t('bpm.approval.context.unavailable');
  const key = BUSINESS_TYPE_KEYS[token];
  return key ? t(key) : token;
});

const STATUS_LABEL_KEYS: Record<(typeof TASK_STATUSES)[number], string> = {
  pending: 'bpm.approval.taskStatus.pending',
  completed: 'bpm.approval.taskStatus.completed',
  rejected: 'bpm.approval.taskStatus.rejected',
  cancelled: 'bpm.approval.taskStatus.cancelled',
};
function historyStatusLabel(status: string | null): string {
  if (status === null) return t('bpm.approval.context.unavailable');
  const key = STATUS_LABEL_KEYS[status as (typeof TASK_STATUSES)[number]];
  if (!key) throw new Error(`Unknown BPM task status: ${status}`);
  return t(key);
}

/** Known snapshot keys have translated labels; unknown business keys remain intact. */
const FORM_FIELD_LABEL_KEYS: Record<string, string> = {
  quotation_no: 'bpm.approval.context.formFieldQuotationNo',
  order_no: 'bpm.approval.context.formFieldOrderNo',
  total_amount: 'bpm.approval.context.formFieldTotalAmount',
  currency: 'bpm.approval.context.formFieldCurrency',
  product_id: 'bpm.approval.context.formFieldProductId',
  planned_quantity: 'bpm.approval.context.formFieldPlannedQuantity',
  work_center_id: 'bpm.approval.context.formFieldWorkCenterId',
};
function formatFormValue(value: unknown): string {
  if (value === null) return '-';
  if (typeof value === 'object') return JSON.stringify(value, null, 2);
  return String(value);
}
const detailRows = computed(() => {
  const formData = props.task?.form_data;
  if (formData == null) return [];
  return Object.entries(formData).map(([key, value]) => {
    const labelKey = FORM_FIELD_LABEL_KEYS[key];
    return { key, label: labelKey ? t(labelKey) : key, value: formatFormValue(value) };
  });
});
</script>

<style scoped>
.task-context {
  margin-bottom: 16px;
}
.detail-rows {
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.detail-row {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.detail-label {
  color: var(--el-text-color-regular);
}
.detail-value {
  margin: 0;
  white-space: pre-wrap;
  color: var(--el-text-color-primary);
  overflow-wrap: anywhere;
}
</style>
