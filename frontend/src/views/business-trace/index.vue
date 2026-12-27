<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  ElTable,
  ElTableColumn,
  ElButton,
  ElForm,
  ElFormItem,
  ElInput,
  ElMessage,
  ElRow,
  ElCol,
  ElDescriptions,
  ElCard,
  ElDivider,
  ElSteps,
  ElStep,
  ElResult,
  ElSelect,
  ElOption,
  ElAlert,
} from 'element-plus';
import NumericInput from '@/components/NumericInput.vue';
import { Search, ArrowRightBold, ArrowLeftBold, Camera } from '@element-plus/icons-vue';
import { isGlobalErrorShown } from '@/api/request';
import {
  getTraceByFiveDimension,
  forwardTrace,
  backwardTrace,
  createTraceSnapshot,
  traceByBill,
  type FullTraceChainResponse,
  type TraceChainResponse,
} from '@/api/business-trace';
import useBreakpoint from '@/composables/useBreakpoint';

const { t } = useI18n({ useScope: 'global' });

const { width } = useBreakpoint();

// 竖屏下三列描述挤压换行、横向步骤条溢出，统一切单列与纵向步骤
const isNarrow = computed(() => width.value < 768);

const traceMode = ref<'five_dimension' | 'forward' | 'backward' | 'by_bill'>('five_dimension');
const fiveDimensionId = ref('');
const traceResult = ref<FullTraceChainResponse | null>(null);
const forwardResult = ref<TraceChainResponse[]>([]);
const backwardResult = ref<TraceChainResponse[]>([]);
const loading = ref(false);
const snapshotMessage = ref('');

const forwardForm = ref({
  supplier_id: 0,
  batch_no: '',
});

const backwardForm = ref({
  customer_id: 0,
  batch_no: '',
});

const byBillForm = ref<{
  kind:
    | 'delivery_no'
    | 'purchase_no'
    | 'sales_no'
    | 'waybill_no'
    | 'customer_code'
    | 'production_no'
    | 'quality_no'
    | 'return_no'
    | 'invoice_no'
    | 'voucher_no';
  no: string;
}>({ kind: 'delivery_no', no: '' });
const byBillResult = ref<TraceChainResponse[]>([]);
const byBillHint = ref('');

/** 单据号追溯：销售/出货/运单/客户编码/采购/生产/质检/退货/应收/凭证任一 → 完整链节点 */
const handleByBillTrace = async () => {
  if (!byBillForm.value.no.trim()) return;
  loading.value = true;
  try {
    const res = (await traceByBill({
      kind: byBillForm.value.kind,
      no: byBillForm.value.no.trim(),
    })) as { data?: { traces?: TraceChainResponse[] }; message?: string };
    byBillResult.value = res.data?.traces || [];
    // 空链时优先展示接口返回的真实说明（后端已按单据实际状态如实区分
    // 「尚未产生下游节点」与「已发货但链节点缺失（写入未成功）」），
    // 接口未带 message 时才回退到现有固定提示文案
    byBillHint.value =
      byBillResult.value.length === 0
        ? res.message && res.message.trim() !== ''
          ? res.message
          : t('businessTrace.byBill.emptyChainHint')
        : '';
  } catch (e: unknown) {
    byBillResult.value = [];
    // 404 由拦截器外显后端友好文案；此处仅兜底未走拦截器的异常路径
    byBillHint.value = isGlobalErrorShown(e) ? '' : t('businessTrace.byBill.notFoundHint');
    // 响应拦截器对失败请求已外显统一提示（error 带 GLOBAL_ERROR_SHOWN 标记），
    // 不再重复弹 toast，避免同一次失败触发两个同文案提示。
    if (!isGlobalErrorShown(e)) {
      const err = e as { message?: string };
      ElMessage.error(err.message || t('businessTrace.byBill.traceFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const stageStatusMap: Record<string, '' | 'error' | 'success' | 'process' | 'finish' | 'wait'> = {
  PURCHASE_RECEIPT: 'success',
  INVENTORY_IN: 'success',
  PRODUCTION_INPUT: 'process',
  PRODUCTION_OUTPUT: 'process',
  INVENTORY_OUT: 'process',
  SALES_DELIVERY: 'success',
};

const handleFiveDimensionTrace = async () => {
  if (!fiveDimensionId.value.trim()) {
    ElMessage.warning(t('businessTrace.message.fiveDimensionIdRequired'));
    return;
  }
  loading.value = true;
  try {
    //   P2-1 修复：const res: any 改为 as 具体类型
    const res = (await getTraceByFiveDimension(fiveDimensionId.value)) as {
      data?: FullTraceChainResponse;
    };
    // 安全检查：防止后端返回 data 为 null 时崩溃
    if (res.data) traceResult.value = res.data;
    snapshotMessage.value = '';
  } catch (error) {
    // 拦截器已外显统一错误提示（带 GLOBAL_ERROR_SHOWN 标记）时不重复弹 toast
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('businessTrace.message.traceFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const handleForwardTrace = async () => {
  if (!forwardForm.value.supplier_id || !forwardForm.value.batch_no) {
    ElMessage.warning(t('businessTrace.message.supplierAndBatchRequired'));
    return;
  }
  loading.value = true;
  try {
    //   P2-1 修复：const res: any 改为 as 具体类型
    const res = (await forwardTrace({
      supplier_id: Number(forwardForm.value.supplier_id),
      batch_no: forwardForm.value.batch_no,
    })) as { data?: { traces?: TraceChainResponse[] } };
    forwardResult.value = res.data?.traces || [];
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('businessTrace.message.forwardTraceFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const handleBackwardTrace = async () => {
  if (!backwardForm.value.customer_id || !backwardForm.value.batch_no) {
    ElMessage.warning(t('businessTrace.message.customerAndBatchRequired'));
    return;
  }
  loading.value = true;
  try {
    //   P2-1 修复：const res: any 改为 as 具体类型
    const res = (await backwardTrace({
      customer_id: Number(backwardForm.value.customer_id),
      batch_no: backwardForm.value.batch_no,
    })) as { data?: { traces?: TraceChainResponse[] } };
    backwardResult.value = res.data?.traces || [];
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('businessTrace.message.backwardTraceFailed'));
    }
  } finally {
    loading.value = false;
  }
};

const handleCreateSnapshot = async (chainId?: string) => {
  const traceChainId = chainId ?? traceResult.value?.trace_chain_id;
  if (!traceChainId) {
    ElMessage.warning(t('businessTrace.message.queryTraceFirst'));
    return;
  }
  loading.value = true;
  try {
    //   P2-1 修复：const res: any 改为 as 具体类型
    const res = (await createTraceSnapshot(traceChainId)) as { data?: string };
    // 安全检查：防止后端返回 data 为 null 时崩溃
    if (res.data) snapshotMessage.value = res.data;
    ElMessage.success(t('businessTrace.message.snapshotCreated'));
  } catch (error) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(t('businessTrace.message.createSnapshotFailed'));
    }
  } finally {
    loading.value = false;
  }
};
</script>

<template>
  <div class="app-container">
    <ElTabs v-model="traceMode" type="card">
      <ElTabPane :label="$t('businessTrace.tab.fiveDimension')" name="five_dimension">
        <ElCard :header="$t('businessTrace.fiveDimensionCardTitle')" class="trace-card">
          <ElRow :gutter="20">
            <ElCol :span="16">
              <ElInput
                v-model="fiveDimensionId"
                :placeholder="$t('businessTrace.placeholder.fiveDimensionId')"
                class="filter-item"
                @keyup.enter="handleFiveDimensionTrace"
              />
            </ElCol>
            <ElCol :span="4">
              <ElButton
                type="primary"
                :loading="loading"
                class="w-full"
                @click="handleFiveDimensionTrace"
              >
                <Search /> {{ $t('businessTrace.button.trace') }}
              </ElButton>
            </ElCol>
            <ElCol :span="4">
              <ElButton
                type="success"
                :disabled="!traceResult"
                :loading="loading"
                class="w-full"
                @click="() => handleCreateSnapshot()"
              >
                <Camera /> {{ $t('businessTrace.button.createSnapshot') }}
              </ElButton>
            </ElCol>
          </ElRow>
          <div v-if="snapshotMessage" class="snapshot-message">
            <ElDivider />
            <span class="success-text">{{ snapshotMessage }}</span>
          </div>
        </ElCard>

        <div v-if="traceResult" class="trace-result">
          <ElCard :header="$t('businessTrace.card.traceChainDetail')" class="detail-card">
            <ElDescriptions :column="isNarrow ? 1 : 3" border>
              <ElDescriptionsItem :label="$t('businessTrace.field.traceChainId')">{{
                traceResult.trace_chain_id
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.fiveDimensionId')">{{
                traceResult.five_dimension_id
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.productId')">{{
                traceResult.product_id
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.batchNo')">{{
                traceResult.batch_no
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.colorNo')">{{
                traceResult.color_no
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.grade')">{{
                traceResult.grade
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.totalStages')">{{
                traceResult.total_stages
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.startTime')">{{
                traceResult.start_time
              }}</ElDescriptionsItem>
              <ElDescriptionsItem :label="$t('businessTrace.field.endTime')">{{
                traceResult.end_time || '-'
              }}</ElDescriptionsItem>
            </ElDescriptions>
          </ElCard>

          <ElCard :header="$t('businessTrace.card.traceFlow')" class="flow-card">
            <ElSteps
              :space="isNarrow ? 0 : 80"
              :direction="isNarrow ? 'vertical' : 'horizontal'"
              :align-center="!isNarrow"
            >
              <ElStep
                v-for="(stage, index) in traceResult.stages"
                :key="stage.stage_id"
                :title="stage.stage_name"
                :description="stage.bill_no"
                :status="stageStatusMap[stage.stage_type] || 'wait'"
              >
                <template #icon>
                  <div class="stage-icon">
                    <span class="stage-number">{{ index + 1 }}</span>
                  </div>
                </template>
              </ElStep>
            </ElSteps>

            <ElDivider />

            <h4>{{ $t('businessTrace.stageDetailTitle') }}</h4>
            <ElTable
              :data="traceResult.stages"
              border
              style="width: 100%"
              :aria-label="$t('businessTrace.stageTableAriaLabel')"
            >
              <ElTableColumn
                prop="stage_id"
                :label="$t('businessTrace.table.stageId')"
                width="100"
              />
              <ElTableColumn
                prop="stage_name"
                :label="$t('businessTrace.table.stageName')"
                width="120"
              />
              <ElTableColumn
                prop="bill_type"
                :label="$t('businessTrace.table.billType')"
                width="120"
              />
              <ElTableColumn prop="bill_no" :label="$t('businessTrace.table.billNo')" width="150" />
              <ElTableColumn
                prop="warehouse_name"
                :label="$t('businessTrace.table.warehouse')"
                width="120"
              />
              <ElTableColumn
                prop="supplier_name"
                :label="$t('businessTrace.table.supplier')"
                width="120"
              />
              <ElTableColumn
                prop="customer_name"
                :label="$t('businessTrace.table.customer')"
                width="120"
              />
              <ElTableColumn
                prop="quantity_meters"
                :label="$t('businessTrace.table.quantityMeters')"
                width="100"
                align="right"
              />
              <ElTableColumn
                prop="quantity_kg"
                :label="$t('businessTrace.table.quantityKg')"
                width="100"
                align="right"
              />
              <ElTableColumn
                prop="created_at"
                :label="$t('businessTrace.table.time')"
                width="150"
              />
            </ElTable>
          </ElCard>
        </div>

        <ElResult
          v-else
          icon="primary"
          :title="$t('businessTrace.empty.fiveDimensionTitle')"
          :sub-title="$t('businessTrace.empty.fiveDimensionSubTitle')"
        />
      </ElTabPane>

      <ElTabPane :label="$t('businessTrace.tab.forward')" name="forward">
        <ElCard :header="$t('businessTrace.card.supplierToCustomer')" class="trace-card">
          <ElForm
            :model="forwardForm"
            label-width="100px"
            :aria-label="$t('businessTrace.form.forwardAriaLabel')"
          >
            <ElRow :gutter="20">
              <ElCol :span="10">
                <ElFormItem :label="$t('businessTrace.field.supplierId')">
                  <NumericInput
                    v-model="forwardForm.supplier_id"
                    integer
                    :placeholder="$t('businessTrace.placeholder.supplierId')"
                  />
                </ElFormItem>
              </ElCol>
              <ElCol :span="10">
                <ElFormItem :label="$t('businessTrace.field.batchNo')">
                  <ElInput
                    v-model="forwardForm.batch_no"
                    :placeholder="$t('businessTrace.placeholder.batchNo')"
                  />
                </ElFormItem>
              </ElCol>
              <ElCol :span="4">
                <ElButton
                  type="primary"
                  :loading="loading"
                  class="w-full"
                  style="margin-top: 24px"
                  @click="handleForwardTrace"
                >
                  <ArrowRightBold /> {{ $t('businessTrace.button.forwardTrace') }}
                </ElButton>
              </ElCol>
            </ElRow>
          </ElForm>
        </ElCard>

        <ElTable
          v-if="forwardResult.length > 0"
          :data="forwardResult"
          border
          fit
          highlight-current-row
          style="width: 100%"
          :aria-label="$t('businessTrace.table.forwardResultAriaLabel')"
        >
          <ElTableColumn prop="id" label="ID" width="80" />
          <ElTableColumn
            prop="trace_chain_id"
            :label="$t('businessTrace.table.traceChainId')"
            width="150"
          />
          <ElTableColumn
            prop="five_dimension_id"
            :label="$t('businessTrace.field.fiveDimensionId')"
          />
          <ElTableColumn prop="batch_no" :label="$t('businessTrace.field.batchNo')" width="120" />
          <ElTableColumn prop="color_no" :label="$t('businessTrace.field.colorNo')" width="100" />
          <ElTableColumn prop="grade" :label="$t('businessTrace.field.grade')" width="100" />
          <ElTableColumn
            prop="current_stage"
            :label="$t('businessTrace.table.currentStage')"
            width="120"
          />
          <ElTableColumn
            prop="current_bill_no"
            :label="$t('businessTrace.table.currentBillNo')"
            width="150"
          />
          <ElTableColumn
            prop="created_at"
            :label="$t('businessTrace.table.createdAt')"
            width="150"
          />
        </ElTable>

        <ElResult
          v-else
          icon="primary"
          :title="$t('businessTrace.empty.queryTitle')"
          :sub-title="$t('businessTrace.empty.forwardSubTitle')"
        />
      </ElTabPane>

      <ElTabPane :label="$t('businessTrace.tab.backward')" name="backward">
        <ElCard :header="$t('businessTrace.card.customerToSupplier')" class="trace-card">
          <ElForm
            :model="backwardForm"
            label-width="100px"
            :aria-label="$t('businessTrace.form.backwardAriaLabel')"
          >
            <ElRow :gutter="20">
              <ElCol :span="10">
                <ElFormItem :label="$t('businessTrace.field.customerId')">
                  <NumericInput
                    v-model="backwardForm.customer_id"
                    integer
                    :placeholder="$t('businessTrace.placeholder.customerId')"
                  />
                </ElFormItem>
              </ElCol>
              <ElCol :span="10">
                <ElFormItem :label="$t('businessTrace.field.batchNo')">
                  <ElInput
                    v-model="backwardForm.batch_no"
                    :placeholder="$t('businessTrace.placeholder.batchNo')"
                  />
                </ElFormItem>
              </ElCol>
              <ElCol :span="4">
                <ElButton
                  type="primary"
                  :loading="loading"
                  class="w-full"
                  style="margin-top: 24px"
                  @click="handleBackwardTrace"
                >
                  <ArrowLeftBold /> {{ $t('businessTrace.button.backwardTrace') }}
                </ElButton>
              </ElCol>
            </ElRow>
          </ElForm>
        </ElCard>

        <ElTable
          v-if="backwardResult.length > 0"
          :data="backwardResult"
          border
          fit
          highlight-current-row
          style="width: 100%"
          :aria-label="$t('businessTrace.table.backwardResultAriaLabel')"
        >
          <ElTableColumn prop="id" label="ID" width="80" />
          <ElTableColumn
            prop="trace_chain_id"
            :label="$t('businessTrace.table.traceChainId')"
            width="150"
          />
          <ElTableColumn
            prop="five_dimension_id"
            :label="$t('businessTrace.field.fiveDimensionId')"
          />
          <ElTableColumn prop="batch_no" :label="$t('businessTrace.field.batchNo')" width="120" />
          <ElTableColumn prop="color_no" :label="$t('businessTrace.field.colorNo')" width="100" />
          <ElTableColumn prop="grade" :label="$t('businessTrace.field.grade')" width="100" />
          <ElTableColumn
            prop="current_stage"
            :label="$t('businessTrace.table.currentStage')"
            width="120"
          />
          <ElTableColumn
            prop="current_bill_no"
            :label="$t('businessTrace.table.currentBillNo')"
            width="150"
          />
          <ElTableColumn
            prop="created_at"
            :label="$t('businessTrace.table.createdAt')"
            width="150"
          />
        </ElTable>

        <ElResult
          v-else
          icon="primary"
          :title="$t('businessTrace.empty.queryTitle')"
          :sub-title="$t('businessTrace.empty.backwardSubTitle')"
        />
      </ElTabPane>
      <ElTabPane :label="$t('businessTrace.tab.byBill')" name="by_bill">
        <ElCard :header="$t('businessTrace.card.byBill')" class="trace-card">
          <ElForm
            :model="byBillForm"
            label-width="110px"
            :aria-label="$t('businessTrace.byBill.title')"
          >
            <ElRow :gutter="20">
              <ElCol :span="6">
                <ElFormItem :label="$t('businessTrace.byBill.kindLabel')">
                  <ElSelect v-model="byBillForm.kind" style="width: 100%">
                    <ElOption
                      :label="$t('businessTrace.byBill.kindDeliveryNo')"
                      value="delivery_no"
                    />
                    <ElOption :label="$t('businessTrace.byBill.kindSalesNo')" value="sales_no" />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindWaybillNo')"
                      value="waybill_no"
                    />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindPurchaseNo')"
                      value="purchase_no"
                    />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindCustomerCode')"
                      value="customer_code"
                    />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindProductionNo')"
                      value="production_no"
                    />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindQualityNo')"
                      value="quality_no"
                    />
                    <ElOption :label="$t('businessTrace.byBill.kindReturnNo')" value="return_no" />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindInvoiceNo')"
                      value="invoice_no"
                    />
                    <ElOption
                      :label="$t('businessTrace.byBill.kindVoucherNo')"
                      value="voucher_no"
                    />
                  </ElSelect>
                </ElFormItem>
              </ElCol>
              <ElCol :span="14">
                <ElFormItem :label="$t('businessTrace.byBill.noLabel')">
                  <ElInput
                    v-model="byBillForm.no"
                    :placeholder="$t('businessTrace.byBill.noPlaceholder')"
                    @keyup.enter="handleByBillTrace"
                  />
                </ElFormItem>
              </ElCol>
              <ElCol :span="4">
                <ElButton
                  type="primary"
                  :loading="loading"
                  class="w-full"
                  style="margin-top: 24px"
                  @click="handleByBillTrace"
                >
                  <Search /> {{ $t('businessTrace.button.trace') }}
                </ElButton>
              </ElCol>
            </ElRow>
          </ElForm>
        </ElCard>

        <ElAlert
          v-if="byBillHint"
          :title="byBillHint"
          type="info"
          :closable="false"
          show-icon
          style="margin-bottom: 12px"
        />
        <ElTable
          v-if="byBillResult.length > 0"
          :data="byBillResult"
          border
          fit
          style="width: 100%"
          class="trace-table"
        >
          <ElTableColumn
            prop="trace_chain_id"
            :label="$t('businessTrace.field.traceChainId')"
            width="200"
          />
          <ElTableColumn
            prop="product_name"
            :label="$t('businessTrace.byBill.colProductName')"
            min-width="140"
          />
          <ElTableColumn
            prop="supplier_name"
            :label="$t('businessTrace.byBill.colSupplierName')"
            min-width="140"
          />
          <ElTableColumn
            prop="customer_name"
            :label="$t('businessTrace.byBill.colCustomerName')"
            min-width="140"
          />
          <ElTableColumn
            prop="warehouse_name"
            :label="$t('businessTrace.byBill.colWarehouseName')"
            min-width="120"
          />
          <ElTableColumn prop="batch_no" :label="$t('businessTrace.field.batchNo')" width="140" />
          <ElTableColumn
            prop="piece_no"
            :label="$t('businessTrace.byBill.colPieceNo')"
            width="140"
          />
          <ElTableColumn prop="color_no" :label="$t('businessTrace.field.colorNo')" width="110" />
          <ElTableColumn
            prop="current_stage"
            :label="$t('businessTrace.byBill.colStage')"
            width="130"
          />
          <ElTableColumn
            prop="current_bill_no"
            :label="$t('businessTrace.byBill.colBillNo')"
            min-width="160"
          />
          <ElTableColumn
            prop="stage_occurred_at"
            :label="$t('businessTrace.byBill.colWhen')"
            width="180"
          />
          <ElTableColumn
            prop="stage_purpose"
            :label="$t('businessTrace.byBill.colWhy')"
            width="110"
          />
          <ElTableColumn
            prop="process_params"
            :label="$t('businessTrace.byBill.colHow')"
            min-width="180"
          >
            <template #default="{ row }">
              {{ row.process_params ? JSON.stringify(row.process_params) : '-' }}
            </template>
          </ElTableColumn>
          <ElTableColumn
            prop="created_at"
            :label="$t('businessTrace.byBill.colTime')"
            width="180"
          />
          <ElTableColumn :label="$t('businessTrace.byBill.colAction')" width="140" fixed="right">
            <template #default="{ row }">
              <ElButton
                type="success"
                link
                :loading="loading"
                @click="handleCreateSnapshot(row.trace_chain_id)"
              >
                {{ $t('businessTrace.button.createSnapshot') }}
              </ElButton>
            </template>
          </ElTableColumn>
        </ElTable>
      </ElTabPane>
    </ElTabs>
  </div>
</template>

<style scoped>
.app-container {
  padding: 20px;
}

.trace-card {
  margin-bottom: 20px;
}

.filter-item {
  width: 100%;
}

.snapshot-message {
  margin-top: 15px;
}

.success-text {
  color: var(--bx-color-success);
}

.trace-result {
  margin-top: 20px;
}

.detail-card {
  margin-bottom: 20px;
}

.flow-card {
  margin-bottom: 20px;
}

.stage-icon {
  width: 40px;
  height: 40px;
  border-radius: 50%;
  background: var(--bx-color-primary-light);
  display: flex;
  align-items: center;
  justify-content: center;
}

.stage-number {
  font-weight: bold;
  color: var(--bx-color-primary);
}

.w-full {
  width: 100%;
}
</style>
