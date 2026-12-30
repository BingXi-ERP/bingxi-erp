<!--
  报价单详情页
  - 顶部按钮：返回 / 编辑 / 提交 / 批准 / 拒绝 / 转订单 / 取消（按状态显示）
  - 描述列表：客户/日期/价格条款/币种/含税/客户等级/MOQ/交期/状态
  - 报价明细表
  - 贸易条款 Tab
  - 金额合计
-->
<template>
  <div v-loading="loading" class="quotation-detail">
    <el-card v-if="quotation">
      <template #header>
        <div class="card-header">
          <span class="title">
            {{ t('quotations.detail.title') }} -
            <span class="quotation-no">{{ quotation.quotation_no }}</span>
          </span>
          <div class="actions">
            <span
              v-if="quotation.status === 'pending_approval' && isSubmitter"
              class="approval-hint"
            >
              {{ t('quotations.detail.selfApprovalBlockedHint') }}
            </span>
            <el-button @click="$router.push('/quotations')">{{
              t('quotations.detail.back')
            }}</el-button>
            <el-button v-permission="PERMISSIONS.PRINT_TASK_CREATE" @click="printVisible = true">
              {{ t('common.print') }}
            </el-button>
            <el-button v-if="canEdit" @click="$router.push(`/quotations/${quotation.id}/edit`)">
              {{ t('quotations.detail.edit') }}
            </el-button>
            <el-button v-if="canSubmit" type="primary" @click="handleSubmit">
              {{ t('quotations.detail.submitApproval') }}
            </el-button>
            <el-button v-if="canApprove" type="success" @click="handleApprove">
              {{ t('quotations.detail.approve') }}
            </el-button>
            <el-button v-if="canReject" type="danger" @click="handleReject">
              {{ t('quotations.detail.reject') }}
            </el-button>
            <el-button v-if="canConvert" type="success" @click="handleConvert">
              {{ t('quotations.detail.convertOrder') }}
            </el-button>
            <el-button
              v-if="canCancel"
              v-permission="PERMISSIONS.QUOTATION_CANCEL"
              type="danger"
              plain
              @click="handleCancel"
            >
              {{ t('quotations.detail.cancel') }}
            </el-button>
          </div>
        </div>
      </template>

      <!-- 基本信息 -->
      <el-descriptions :column="isPhone ? 1 : 3" border>
        <el-descriptions-item :label="t('quotations.detail.labelCustomer')">
          {{ quotation.customer_name }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelQuotationDate')">{{
          quotation.quotation_date
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelValidUntil')">{{
          quotation.valid_until
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelPriceTerms')">{{
          quotation.price_terms
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelCurrency')">
          {{ quotation.currency }} ({{ t('quotations.detail.exchangeRateLabel') }}
          {{ quotation.exchange_rate }})
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelTaxInclusive')">
          {{ quotation.tax_inclusive ? t('quotations.detail.yes') : t('quotations.detail.no') }} ({{
            t('quotations.detail.taxRateLabel')
          }}
          {{ quotation.tax_rate }}%)
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelCustomerLevel')">
          {{ quotation.customer_level || '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelMoq')">
          {{ quotation.moq ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelLeadTime')">
          {{ quotation.lead_time_days ?? '-' }} {{ t('quotations.detail.leadTimeUnit') }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('quotations.detail.labelStatus')" :span="3">
          <el-tag :type="tagType(quotation.status)">
            {{ statusLabel(quotation.status) }}
          </el-tag>
          <span v-if="quotation.approved_at" class="approved-info">
            {{ t('quotations.detail.approvalTimeLabel') }}{{ quotation.approved_at }}
            {{ t('quotations.detail.approverLabel') }}{{ quotation.approved_by_name }}
          </span>
        </el-descriptions-item>
        <!-- 审批结论回显：approval_reason 为后端出参原文；出参有值才出行，
             与下方拒绝行同判据（理由列上线前批准的历史行该列为空，不出空行） -->
        <el-descriptions-item
          v-if="quotation.approval_reason"
          :label="t('actionForm.approvalReasonTitle')"
          :span="3"
        >
          <span>{{ quotation.approval_reason }}</span>
        </el-descriptions-item>
        <el-descriptions-item
          v-if="quotation.rejection_reason"
          :label="t('quotations.detail.labelRejectionReason')"
          :span="3"
        >
          <span class="rejection-reason">{{ quotation.rejection_reason }}</span>
        </el-descriptions-item>
        <el-descriptions-item
          v-if="quotation.converted_sales_order_id"
          :label="t('quotations.detail.labelConvertedOrder')"
          :span="3"
        >
          {{ t('quotations.detail.salesOrderIdPrefix') }}{{ quotation.converted_sales_order_id
          }}{{ t('quotations.detail.convertedTimeLabel') }}{{ quotation.converted_at }}
        </el-descriptions-item>
        <el-descriptions-item
          v-if="quotation.notes"
          :label="t('quotations.detail.labelRemark')"
          :span="3"
        >
          {{ quotation.notes }}
        </el-descriptions-item>
      </el-descriptions>

      <!-- 报价明细 -->
      <h3 class="section-title">
        {{ t('quotations.detail.itemsTitle', { count: quotation.items?.length || 0 }) }}
      </h3>
      <!-- 手机端：明细单列卡片，字段与动作与桌面表格等价 -->
      <section v-if="isPhone" class="quot-items-mobile">
        <ul class="card-list" :aria-label="t('quotations.detail.itemsTableAriaLabel')">
          <li v-for="(row, index) in quotation.items" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('quotations.detail.colProduct') }}</dt>
                <dd>{{ row.product_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colColor') }}</dt>
                <dd>{{ row.color_code || '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colSpec') }}</dt>
                <dd>{{ row.specification || '-' }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colUnit') }}</dt>
                <dd>{{ row.unit }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colQuantity') }}</dt>
                <dd>{{ row.quantity }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colQuantityKg') }}</dt>
                <dd>
                  {{
                    row.quantity_kg !== null && row.quantity_kg !== undefined
                      ? row.quantity_kg
                      : '-'
                  }}
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colPricingKg') }}</dt>
                <dd>
                  {{
                    row.pricing_kg !== null && row.pricing_kg !== undefined ? row.pricing_kg : '-'
                  }}
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colUnitPrice') }}</dt>
                <dd>{{ formatAmount(row.unit_price) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colUnitPriceWithTax') }}</dt>
                <dd>{{ formatAmount(row.unit_price_with_tax) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.guidePrice') }}</dt>
                <dd>
                  {{
                    row.guide_price !== null && row.guide_price !== undefined
                      ? row.guide_price
                      : '-'
                  }}
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.guidePriceVerdict') }}</dt>
                <dd>{{ guidePriceVerdictLabel(row) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.detail.colAmount') }}</dt>
                <dd>{{ formatAmount(row.amount) }}</dd>
              </div>
            </dl>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        :data="quotation.items"
        border
        :empty-text="t('quotations.detail.emptyItems')"
        :aria-label="t('quotations.detail.itemsTableAriaLabel')"
      >
        <el-table-column type="index" label="#" width="50" align="center" />
        <el-table-column :label="t('quotations.detail.colProduct')" min-width="180">
          <template #default="{ row }">
            {{ row.product_name }}
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.colColor')" width="100">
          <template #default="{ row }">{{ row.color_code || '-' }}</template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.colSpec')" min-width="140">
          <template #default="{ row }">{{ row.specification || '-' }}</template>
        </el-table-column>
        <el-table-column prop="unit" :label="t('quotations.detail.colUnit')" width="80" />
        <el-table-column
          prop="quantity"
          :label="t('quotations.detail.colQuantity')"
          width="100"
          align="right"
        />
        <el-table-column :label="t('quotations.detail.colQuantityKg')" width="130" align="right">
          <template #default="{ row }">
            {{ row.quantity_kg !== null && row.quantity_kg !== undefined ? row.quantity_kg : '-' }}
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.colPricingKg')" width="130" align="right">
          <template #default="{ row }">
            {{ row.pricing_kg !== null && row.pricing_kg !== undefined ? row.pricing_kg : '-' }}
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.colUnitPrice')" width="120" align="right">
          <template #default="{ row }">{{ formatAmount(row.unit_price) }}</template>
        </el-table-column>
        <el-table-column
          :label="t('quotations.detail.colUnitPriceWithTax')"
          width="120"
          align="right"
        >
          <template #default="{ row }">{{ formatAmount(row.unit_price_with_tax) }}</template>
        </el-table-column>
        <!-- 指导价只读列：后端十进制字符串原样展示（不 Number 化丢精度），取不到显示「-」 -->
        <el-table-column :label="t('quotations.detail.guidePrice')" width="120" align="right">
          <template #default="{ row }">
            <span v-if="row.guide_price !== null && row.guide_price !== undefined">{{
              row.guide_price
            }}</span>
            <span v-else>-</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.guidePriceVerdict')" min-width="180">
          <template #default="{ row }">{{ guidePriceVerdictLabel(row) }}</template>
        </el-table-column>
        <el-table-column :label="t('quotations.detail.colAmount')" width="140" align="right">
          <template #default="{ row }">{{ formatAmount(row.amount) }}</template>
        </el-table-column>
      </el-table>

      <!-- 贸易条款 -->
      <h3 class="section-title">{{ t('quotations.detail.sectionTerms') }}</h3>
      <el-tabs v-if="hasTerms">
        <el-tab-pane
          v-for="(group, type) in groupedTerms"
          :key="type"
          :label="termTypeLabel(type as TermType)"
        >
          <div v-for="(term, idx) in group" :key="term.id || idx" class="term-item">
            <span class="term-index">{{ idx + 1 }}.</span>
            <span>{{ term.term_value }}</span>
          </div>
        </el-tab-pane>
      </el-tabs>
      <el-empty v-else :description="t('quotations.detail.emptyTerms')" :image-size="60" />

      <!-- 金额合计 -->
      <div class="totals">
        <span
          >{{ t('quotations.detail.subtotal') }}{{ quotation.currency }}
          {{ formatAmount(quotation.subtotal) }}</span
        >
        <span
          >{{ t('quotations.detail.taxAmount') }}{{ quotation.currency }}
          {{ formatAmount(quotation.tax_amount) }}</span
        >
        <span class="grand-total">
          {{ t('quotations.detail.total') }}{{ quotation.currency }}
          {{ formatAmount(quotation.total_amount) }}
        </span>
      </div>

      <div class="meta">
        <span>{{ t('quotations.detail.createdAt') }}{{ quotation.created_at }}</span>
        <span>{{ t('quotations.detail.updatedAt') }}{{ quotation.updated_at }}</span>
      </div>
    </el-card>

    <el-empty
      v-else-if="!loading"
      :description="
        loadFailed ? t('quotations.detail.loadFailed') : t('quotations.detail.notExist')
      "
    />
    <PrintDocumentDialog
      v-if="quotation"
      v-model:visible="printVisible"
      doc-type="sales_quotation"
      :doc-id="quotation.id"
      :doc-label="quotation.quotation_no"
    />
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { ref, computed, onMounted } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { logAuxLoadFailure } from '@/utils/logger';
import { promptApprovalReason, promptRejectReason } from '@/composables/useActionPrompts';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { compareDecimalStrings, formatCurrencyAmount } from '@/utils/money';
import { getCurrencyList, type Currency } from '@/api/currency';
import { useUserStore } from '@/store/user';
import { hasRoutePermission } from '@/router';
import { PERMISSIONS } from '@/constants/permissions';
import PrintDocumentDialog from '@/components/Print/PrintDocumentDialog.vue';
import {
  getQuotation,
  submitQuotation,
  approveQuotation,
  rejectQuotation,
  cancelQuotation,
  convertQuotation,
  QUOTATION_STATUS_TAG_TYPES,
  TERM_TYPE_LABELS,
  type QuotationItemResponseDto,
  type QuotationResponseDto,
  type QuotationStatus,
  type TermType,
  type QuotationTermResponseDto,
  type ConvertResponse,
} from '@/api/quotation';
import { canCancelQuotation, QUOTATION_STATUS_LABEL_KEYS } from '@/utils/quotation-status';

/** el-tag 类型联合（与 element-plus TagProps.type 对齐） */
type TagType = '' | 'success' | 'warning' | 'info' | 'danger';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const route = useRoute();
const router = useRouter();
const userStore = useUserStore();
const loading = ref(false);
const quotation = ref<QuotationResponseDto | null>(null);
/** 详情请求失败标记：失败时不得把错误掩蔽成「报价单不存在」 */
const loadFailed = ref(false);
const printVisible = ref(false);

/** 加载详情 */
async function loadData() {
  const id = Number(route.params.id);
  if (!id) {
    loadFailed.value = true;
    return;
  }
  loading.value = true;
  loadFailed.value = false;
  try {
    const res = await getQuotation(id);
    quotation.value = res.data as QuotationResponseDto;
    applyQuoteCurrency(quotation.value?.currency);
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.detail.loadFailed')
      );
    }
    quotation.value = null;
    loadFailed.value = true;
  } finally {
    loading.value = false;
  }
}

/** 按钮可见性（状态门与权限键同判）：权限码与路由守卫同源判定，后端仍以同一键二次鉴权 */
const userPermissions = computed<readonly string[]>(() => userStore.userInfo?.permissions || []);

const canEdit = computed(
  () =>
    !!quotation.value &&
    ['draft', 'rejected'].includes(quotation.value.status) &&
    hasRoutePermission(PERMISSIONS.QUOTATION_UPDATE, userPermissions.value)
);
const canSubmit = computed(
  () =>
    !!quotation.value &&
    ['draft', 'rejected'].includes(quotation.value.status) &&
    hasRoutePermission(PERMISSIONS.QUOTATION_SUBMIT, userPermissions.value)
);
// 内控门：提交人不得审批自己提交的单据（pending_approval 的单据是被
// 金额阶梯/超折扣/指导价门拦下须他人裁决的，提交人自批等于绕过这些门。
// 后端 approve/reject 同口径硬校验兜底，此处仅隐藏入口（避免点了才报错）。
const isSubmitter = computed(
  () =>
    quotation.value?.submitted_by != null && quotation.value.submitted_by === userStore.userInfo?.id
);
const canApprove = computed(
  () =>
    quotation.value?.status === 'pending_approval' &&
    !isSubmitter.value &&
    hasRoutePermission(PERMISSIONS.QUOTATION_APPROVE, userPermissions.value)
);
const canReject = computed(
  () =>
    quotation.value?.status === 'pending_approval' &&
    !isSubmitter.value &&
    hasRoutePermission(PERMISSIONS.QUOTATION_REJECT, userPermissions.value)
);
const canConvert = computed(
  () =>
    quotation.value?.status === 'approved' &&
    // 已转单的报价不可再转（转单不改 status，只写 converted_sales_order_id）
    !quotation.value?.converted_sales_order_id &&
    hasRoutePermission(PERMISSIONS.QUOTATION_CREATE, userPermissions.value)
);
const canCancel = computed(
  () =>
    !!quotation.value &&
    canCancelQuotation(quotation.value.status) &&
    hasRoutePermission(PERMISSIONS.QUOTATION_CANCEL, userPermissions.value)
);

/** 贸易条款按类型分组 */
const groupedTerms = computed(() => {
  if (!quotation.value?.terms) return {} as Record<TermType, QuotationTermResponseDto[]>;
  const groups: Record<string, QuotationTermResponseDto[]> = {};
  for (const t of quotation.value.terms) {
    if (!groups[t.term_type]) groups[t.term_type] = [];
    groups[t.term_type].push(t);
  }
  return groups as Record<TermType, QuotationTermResponseDto[]>;
});

const hasTerms = computed(() => quotation.value?.terms && quotation.value.terms.length > 0);

function statusLabel(s: QuotationStatus): string {
  return t(QUOTATION_STATUS_LABEL_KEYS[s]) || s;
}

function tagType(s: QuotationStatus): TagType {
  return (QUOTATION_STATUS_TAG_TYPES[s] || '') as TagType;
}

function termTypeLabel(type: TermType): string {
  return TERM_TYPE_LABELS[type] || type;
}

/** 币种主数据（symbol + name 同步取自同一币种记录，不得只换符号不换单位） */
const currencyOptions = ref<Currency[]>([]);
const currencySymbol = ref('');
const currencyName = ref('');

/** 报价单结算币种对应的符号与名称：取不到主数据时留空，不伪造符号或单位名 */
function applyQuoteCurrency(currencyCode?: string | null) {
  const hit = currencyOptions.value.find(c => c.code === currencyCode);
  currencySymbol.value = hit?.symbol ?? '';
  currencyName.value = hit?.name ?? '';
}

async function loadCurrencies() {
  try {
    const res = await getCurrencyList();
    currencyOptions.value = res.data ?? [];
  } catch (error) {
    logAuxLoadFailure(t('quotations.detail.currencyLoadFailed'), error);
    currencyOptions.value = [];
  }
}

/** 金额展示：后端 rust_decimal 出参形态是 JSON 十进制字符串，须经 utils/money 归一后展示，
 *  并按结算币种带出符号与币种名称（¥1,130.00（人民币）） */
function formatAmount(value?: string | null): string {
  return formatCurrencyAmount(value, currencySymbol.value, currencyName.value);
}

/** 指导价三分支判定：低于指导价或无基准须主管审批；不低于则可自批（仍受金额与折扣门约束） */
function guidePriceVerdictLabel(row: QuotationItemResponseDto): string {
  if (row.guide_price === null || row.guide_price === undefined) {
    return t('quotations.detail.verdictMissing');
  }
  return String(row.unit_price) !== '' &&
    compareDecimalStrings(String(row.unit_price), String(row.guide_price)) < 0
    ? t('quotations.detail.verdictBelow')
    : t('quotations.detail.verdictOk');
}

/** 提交审批 */
async function handleSubmit() {
  if (!quotation.value) return;
  const res = await submitQuotation(quotation.value.id);
  ElMessage.success(
    res.data?.status === 'approved'
      ? t('quotations.detail.submitSelfApproved')
      : t('quotations.detail.submitToSupervisor')
  );
  loadData();
}

/** 批准 */
async function handleApprove() {
  if (!quotation.value) return;
  // 批准理由后端必填：先经 promptApprovalReason(true) 采集再提交，取消即中止；理由落 sales_quotations.approval_reason 列
  const approvalReason = await promptApprovalReason(true);
  if (approvalReason === null) return;
  await approveQuotation(quotation.value.id, approvalReason);
  ElMessage.success(t('quotations.detail.approveSuccess'));
  loadData();
}

/** 拒绝 */
async function handleReject() {
  if (!quotation.value) return;
  // 拒绝理由后端必填：经 promptRejectReason() 采集，取消即中止；理由落 sales_quotations.rejection_reason 列
  const reason = await promptRejectReason();
  if (reason === null) return;
  await rejectQuotation(quotation.value.id, reason);
  ElMessage.success(t('quotations.detail.rejectSuccess'));
  loadData();
}

/** 转销售订单 */
async function handleConvert() {
  if (!quotation.value) return;
  try {
    await ElMessageBox.confirm(
      t('quotations.detail.convertConfirmText', { no: quotation.value.quotation_no }),
      t('quotations.detail.convertConfirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('quotations.detail.handleConvert', error);
  }
  const res = await convertQuotation(quotation.value.id);
  const order: ConvertResponse | undefined = res.data;
  ElMessage.success(t('quotations.detail.convertSuccess', { id: order?.id }));
  if (order?.id) {
    router.push(`/sales/orders/${order.id}`);
  } else {
    loadData();
  }
}

/** 取消 */
async function handleCancel() {
  if (!quotation.value) return;
  try {
    await ElMessageBox.confirm(
      t('quotations.detail.cancelConfirmText', { no: quotation.value.quotation_no }),
      t('quotations.detail.cancelConfirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('quotations.detail.handleCancel', error);
  }
  await cancelQuotation(quotation.value.id);
  ElMessage.success(t('quotations.detail.cancelSuccess'));
  await loadData();
}

onMounted(async () => {
  await loadCurrencies();
  await loadData();
});
</script>

<style scoped>
.quotation-detail {
  padding: 16px;
}
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
}
.title {
  font-size: 20px;
  font-weight: 600;
}
.quotation-no {
  color: var(--bx-color-primary);
  font-family: monospace;
}
.actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.section-title {
  margin: 24px 0 12px 0;
  font-size: 16px;
  font-weight: 600;
  color: var(--bx-text-primary);
  border-left: 3px solid var(--bx-color-primary);
  padding-left: 8px;
}
.term-item {
  padding: 8px 0;
  display: flex;
  gap: 8px;
}
.term-index {
  font-weight: 600;
  color: var(--bx-text-secondary);
  min-width: 24px;
}
.approved-info {
  margin-left: 12px;
  font-size: 14px;
  color: var(--bx-text-secondary);
}
.rejection-reason {
  color: var(--bx-color-danger);
}
.totals {
  text-align: right;
  margin: 20px 0;
  font-size: 16px;
  display: flex;
  justify-content: flex-end;
  gap: 24px;
}
.totals .grand-total {
  font-weight: bold;
  color: var(--bx-color-danger);
  font-size: 20px;
}
.meta {
  margin-top: 16px;
  padding-top: 12px;
  border-top: 1px dashed var(--bx-border-base);
  font-size: 14px;
  color: var(--bx-text-secondary);
  display: flex;
  gap: 24px;
}

.quot-items-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.quot-items-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.quot-items-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.quot-items-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.quot-items-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.quot-items-mobile .field-emphasis dd {
  font-weight: 500;
}

.approval-hint {
  color: var(--el-color-warning);
  font-size: 14px;
  align-self: center;
}
</style>
