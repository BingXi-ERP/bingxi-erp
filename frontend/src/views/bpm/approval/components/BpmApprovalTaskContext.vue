<!--
  BpmApprovalTaskContext.vue - 审批任务上下文（申请人/单号/单据要点/审批人）
  供同意/拒绝、转交弹窗回显当前在审的单据，避免只看到节点名而不知道审的是什么。
  字段均来自后端 TaskWithApplicant 联查回填（applicant_name / instance_no / instance_title / form_data）。
-->
<template>
  <el-descriptions
    class="task-context"
    :column="1"
    border
    size="small"
    :aria-label="t('bpm.approval.context.ariaLabel')"
  >
    <el-descriptions-item :label="t('bpm.approval.context.applicant')">
      {{ task?.applicant_name || '-' }}
    </el-descriptions-item>
    <el-descriptions-item :label="t('bpm.approval.context.taskNo')">
      {{ task?.task_no || '-' }}
    </el-descriptions-item>
    <el-descriptions-item :label="t('bpm.approval.context.instanceNo')">
      {{ task?.instance_no || '-' }}
    </el-descriptions-item>
    <el-descriptions-item :label="t('bpm.approval.context.docTitle')">
      {{ task?.instance_title || '-' }}
    </el-descriptions-item>
    <el-descriptions-item :label="t('bpm.approval.context.approver')">
      {{ task?.actual_handler_name || '-' }}
    </el-descriptions-item>
    <el-descriptions-item :label="t('bpm.approval.context.details')">
      <div v-if="detailRows.length > 0" class="detail-rows">
        <div v-for="row in detailRows" :key="row.key" class="detail-row">
          <span class="detail-label">{{ row.label }}</span>
          <span class="detail-value">{{ row.value }}</span>
        </div>
      </div>
      <span v-else>-</span>
    </el-descriptions-item>
  </el-descriptions>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { ApprovalTask } from '@/api/bpm-enhanced';

const { t } = useI18n({ useScope: 'global' });

const props = defineProps<{
  task: ApprovalTask | null;
}>();

/** 表单快照已知键 → i18n 标签键（未知键按原键名展示，不伪造文案） */
const FORM_FIELD_LABEL_KEYS: Record<string, string> = {
  quotation_no: 'bpm.approval.context.formFieldQuotationNo',
  order_no: 'bpm.approval.context.formFieldOrderNo',
  total_amount: 'bpm.approval.context.formFieldTotalAmount',
  currency: 'bpm.approval.context.formFieldCurrency',
  product_id: 'bpm.approval.context.formFieldProductId',
  planned_quantity: 'bpm.approval.context.formFieldPlannedQuantity',
  work_center_id: 'bpm.approval.context.formFieldWorkCenterId',
};

interface DetailRow {
  key: string;
  label: string;
  value: string;
}

function formatFormValue(value: unknown): string {
  if (value === null || value === undefined) return '-';
  if (typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean') {
    return String(value);
  }
  return JSON.stringify(value);
}

const detailRows = computed<DetailRow[]>(() => {
  const formData = props.task?.form_data;
  if (!formData || typeof formData !== 'object') return [];
  return Object.entries(formData).map(([key, value]) => {
    const labelKey = FORM_FIELD_LABEL_KEYS[key];
    return {
      key,
      label: labelKey ? t(labelKey) : key,
      value: formatFormValue(value),
    };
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
  color: var(--el-text-color-primary);
  overflow-wrap: anywhere;
}
</style>
