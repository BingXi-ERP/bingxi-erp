<!--
  ProductionDetail.vue - 生产管理订单详情
  拆分自 production/index.vue（P14 批 2 I-3 ）
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-dialog
    class="document-large-dialog"
    :model-value="visible"
    :title="t('production.detail.title')"
    :width="isPhone ? '95%' : '1280px'"
    destroy-on-close
    :aria-label="t('production.detail.ariaLabel')"
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <div v-if="order" class="detail-content">
      <el-descriptions :column="2" border>
        <el-descriptions-item :label="t('production.detail.labelOrderNo')">{{
          order.order_no
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelProductId')">{{
          order.product_id
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelProductName')">{{
          order.product_name || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelWorkCenter')">{{
          order.work_center_id || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelPlannedQuantity')">{{
          order.planned_quantity
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelActualQuantity')">{{
          order.actual_quantity || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelScheduledStart')">{{
          order.planned_start_date?.substring(0, 10) || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelScheduledEnd')">{{
          order.planned_end_date?.substring(0, 10) || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelActualStart')">{{
          order.actual_start_date?.substring(0, 10) || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelActualEnd')">{{
          order.actual_end_date?.substring(0, 10) || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelStatus')">
          <el-tag :type="statusTagType">{{ statusLabel(order.status) }}</el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelPriority')">{{
          order.priority
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelCreateTime')" :span="2">
          {{ formatDateTime(order.created_at) }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('production.detail.labelRemark')" :span="2">{{
          order.remarks || '-'
        }}</el-descriptions-item>
      </el-descriptions>

      <div class="stage-trail">
        <div class="stage-flow" :aria-label="t('production.detail.trailTitle')">
          <span
            v-for="stage in stageFlow"
            :key="stage"
            class="stage-flow-item"
            :class="{ active: isStageFlowActive(stage) }"
          >
            {{ stage }}
          </span>
        </div>
        <div class="trail-title-row">
          <span class="trail-title">{{ t('production.detail.trailTitle') }}</span>
          <span class="trail-subtitle">{{ t('production.detail.trailSubtitle') }}</span>
        </div>
        <el-table
          v-loading="trailLoading"
          :data="trailLogs"
          size="small"
          border
          :empty-text="t('production.detail.trailEmpty')"
        >
          <el-table-column :label="t('production.detail.trailColTime')" width="180">
            <template #default="{ row }">
              <span>{{ row.created_at || '-' }}</span>
            </template>
          </el-table-column>
          <el-table-column :label="t('production.detail.trailColOperator')" width="120">
            <template #default="{ row }">{{ row.username || '-' }}</template>
          </el-table-column>
          <el-table-column :label="t('production.detail.trailColOperation')" width="120">
            <template #default="{ row }">{{ row.operation_type || '-' }}</template>
          </el-table-column>
          <el-table-column :label="t('production.detail.trailColDescription')">
            <template #default="{ row }">{{ row.description || '-' }}</template>
          </el-table-column>
        </el-table>
      </div>
    </div>
    <template #footer>
      <el-button @click="emit('update:visible', false)">{{
        t('production.detail.buttonClose')
      }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { useBreakpoint } from '@/composables/useBreakpoint';

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import {
  getProductionOrder,
  getProductionOrderLogs,
  getStageStatusLabel,
  OUTSOURCING_STAGE_FLOW_ORDER,
  type ProductionOrder,
  type ProductionOrderAuditLog,
} from '@/api/production';
import { getStatusLabel, getStatusType } from '../composables/prdFmts';
import { formatDateTime } from '@/utils';

const { t } = useI18n({ useScope: 'global' });

const props = defineProps<{
  visible: boolean;
  order: ProductionOrder | null;
}>();

const emit = defineEmits<{
  'update:visible': [v: boolean];
}>();

// 详情回源：打开时按 ID 拉取最新订单，失败保留行数据
const freshOrder = ref<ProductionOrder | null>(null);

watch(
  () => props.visible,
  async val => {
    if (val && props.order?.id) {
      try {
        const res = await getProductionOrder(props.order.id);
        if (res.data) freshOrder.value = res.data;
      } catch (e) {
        if (!isGlobalErrorShown(e)) {
          ElMessage.error((e as Error).message || t('common.message.operationFailed'));
        }
      }
      // 流转留痕只读拉取后端真实审计记录；失败不阻断详情主体
      void loadTrailLogs(props.order.id);
    } else if (!val) {
      freshOrder.value = null;
      trailLogs.value = [];
    }
  }
);

// 模板优先展示回源后的最新数据，回源失败回退行数据
const order = computed(() => freshOrder.value ?? props.order);

const statusLabel = getStatusLabel;

// 状态配色与列表同源（prdFmts 取后端真实状态机取值），以回源后的最新订单为准
const statusTagType = computed(() => getStatusType(order.value?.status || ''));

// 外发工序流转留痕：只读展示后端真实审计记录，不虚构未落库字段
const trailLogs = ref<ProductionOrderAuditLog[]>([]);
const trailLoading = ref(false);

/** 17 态外发工序流程展示（含中断态，按词表顺序渲染） */
const stageFlow = computed(() =>
  [...OUTSOURCING_STAGE_FLOW_ORDER, 'PAUSED', 'CANCELLED'].map(value => getStageStatusLabel(value))
);

/** 当前订单对应的流程节点高亮（取值来自真实订单 status，非伪造历史） */
const isStageFlowActive = (stage: string) =>
  stage === getStageStatusLabel(order.value?.status || '');

const loadTrailLogs = async (orderId: number) => {
  trailLoading.value = true;
  try {
    const res = await getProductionOrderLogs(orderId);
    trailLogs.value = res.data.logs;
  } catch (e) {
    trailLogs.value = [];
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('production.detail.trailLoadFailed'));
    }
  } finally {
    trailLoading.value = false;
  }
};
</script>

<style scoped>
.stage-trail {
  margin-top: 16px;
}

.stage-flow {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 8px;
  border: 1px solid var(--bx-border-base);
  border-radius: 4px;
  background: var(--bx-bg-subtle);
}

.stage-flow-item {
  padding: 2px 8px;
  font-size: 12px;
  color: var(--bx-text-secondary);
  border-radius: 2px;
}

.stage-flow-item.active {
  color: var(--bx-text-light);
  background: var(--bx-color-primary);
}

.trail-title-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin: 12px 0 8px;
}

.trail-title {
  font-weight: 600;
}

.trail-subtitle {
  font-size: 12px;
  color: var(--bx-text-secondary);
}
</style>
