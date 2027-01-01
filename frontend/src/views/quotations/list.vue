<!--
  报价单列表页
  - 筛选（客户/状态）
  - 表格 + 分页
  - 行操作：查看 / 复制为新单 / 编辑（draft, rejected） / 转订单（approved） / 取消（非 converted/cancelled）
-->
<template>
  <div class="quotation-list">
    <el-card>
      <template #header>
        <div class="card-header">
          <span class="title">{{ t('quotations.list.title') }}</span>
          <div style="display: flex; gap: 8px">
            <el-button @click="showExpiring(false)">
              {{ t('quotations.list.expiringSoon') }}
            </el-button>
            <el-button @click="showExpiring(true)">
              {{ t('quotations.list.expired') }}
            </el-button>
            <el-button type="primary" @click="$router.push('/quotations/new')">
              <el-icon><Plus /></el-icon>
              {{ t('quotations.list.createNew') }}
            </el-button>
          </div>
        </div>
      </template>

      <!-- 筛选区 -->
      <el-form
        :inline="true"
        :model="filters"
        class="filter-form"
        :aria-label="t('quotations.list.filterAriaLabel')"
      >
        <el-form-item :label="t('quotations.list.keywordLabel')">
          <el-input
            v-model="filters.keyword"
            clearable
            :placeholder="t('quotations.list.keywordPlaceholder')"
            style="width: 220px"
            @keyup.enter="handleSearch"
          />
        </el-form-item>
        <el-form-item :label="t('quotations.list.labelCustomer')">
          <el-select
            v-model="filters.customer_id"
            clearable
            filterable
            :placeholder="t('quotations.list.allCustomers')"
            style="width: 200px"
          >
            <el-option
              v-for="c in customers"
              :key="c.id"
              :label="c.customer_name || c.name"
              :value="c.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('quotations.list.labelStatus')">
          <el-select
            v-model="filters.status"
            clearable
            :placeholder="t('quotations.list.allStatus')"
            style="width: 160px"
          >
            <el-option
              v-for="(key, value) in QUOTATION_STATUS_LABEL_KEYS"
              :key="value"
              :label="t(key)"
              :value="value"
            />
          </el-select>
        </el-form-item>
        <el-form-item>
          <el-button type="primary" @click="handleSearch">{{
            t('quotations.list.search')
          }}</el-button>
          <el-button @click="handleReset">{{ t('quotations.list.reset') }}</el-button>
        </el-form-item>
      </el-form>

      <!-- 手机端：单列卡片，字段与动作与桌面表格等价 -->
      <section v-if="isPhone" v-loading="loading" class="quotation-mobile">
        <ul class="card-list" :aria-label="t('quotations.list.tableAriaLabel')">
          <li v-for="(row, index) in quotations" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('quotations.list.colQuotationNo') }}</dt>
                <dd>{{ row.quotation_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colCustomer') }}</dt>
                <dd>{{ row.customer_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colQuotationDate') }}</dt>
                <dd>{{ formatDateOnly(String(row.quotation_date ?? '')) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colValidUntil') }}</dt>
                <dd>{{ formatDateOnly(String(row.valid_until ?? '')) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colPriceTerms') }}</dt>
                <dd>{{ row.price_terms }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colAmount') }}</dt>
                <dd>{{ formatAmount(row.total_amount, row.currency) }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('quotations.list.colStatus') }}</dt>
                <dd>
                  <el-tag :type="tagType(row.status as QuotationStatus)">
                    {{
                      t(QUOTATION_STATUS_LABEL_KEYS[row.status as QuotationStatus]) || row.status
                    }}
                  </el-tag>
                </dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="goDetail(row)">
                {{ t('quotations.list.view') }}
              </el-button>
              <el-button @click="goCopy(row)">
                {{ t('quotations.list.copy') }}
              </el-button>
              <el-button
                v-if="row.status === 'draft' || row.status === 'rejected'"
                v-permission="PERMISSIONS.QUOTATION_UPDATE"
                @click="goEdit(row)"
              >
                {{ t('quotations.list.edit') }}
              </el-button>
              <el-button
                v-if="row.status === 'approved' && !row.converted_sales_order_id"
                type="success"
                @click="handleConvert(row)"
              >
                {{ t('quotations.list.convertOrder') }}
              </el-button>
              <el-button
                v-if="canCancelQuotation(row.status)"
                v-permission="PERMISSIONS.QUOTATION_CANCEL"
                type="danger"
                @click="handleCancel(row)"
              >
                {{ t('quotations.list.cancel') }}
              </el-button>
              <el-button type="warning" @click="showTerms(row)">
                {{ t('quotations.list.terms') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="loading"
        :data="quotations"
        stripe
        border
        style="width: 100%"
        :empty-text="t('quotations.list.emptyText')"
        :aria-label="t('quotations.list.tableAriaLabel')"
      >
        <el-table-column
          prop="quotation_no"
          :label="t('quotations.list.colQuotationNo')"
          width="170"
        />
        <el-table-column
          :label="t('quotations.list.colCustomer')"
          min-width="180"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            {{ row.customer_name }}
          </template>
        </el-table-column>
        <el-table-column
          prop="quotation_date"
          :label="t('quotations.list.colQuotationDate')"
          width="120"
        />
        <el-table-column
          prop="valid_until"
          :label="t('quotations.list.colValidUntil')"
          width="120"
        />
        <el-table-column :label="t('quotations.list.colPriceTerms')" width="100">
          <template #default="{ row }">{{ row.price_terms }}</template>
        </el-table-column>
        <el-table-column :label="t('quotations.list.colAmount')" width="180" align="right">
          <template #default="{ row }">
            {{ formatAmount(row.total_amount, row.currency) }}
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.list.colStatus')" width="120" align="center">
          <template #default="{ row }">
            <el-tag :type="tagType(row.status as QuotationStatus)">
              {{ t(QUOTATION_STATUS_LABEL_KEYS[row.status as QuotationStatus]) || row.status }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('quotations.list.colAction')" width="360" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="goDetail(row)">{{
              t('quotations.list.view')
            }}</el-button>
            <el-button link type="primary" @click="goCopy(row)">
              {{ t('quotations.list.copy') }}
            </el-button>
            <el-button
              v-if="row.status === 'draft' || row.status === 'rejected'"
              v-permission="PERMISSIONS.QUOTATION_UPDATE"
              link
              type="primary"
              @click="goEdit(row)"
            >
              {{ t('quotations.list.edit') }}
            </el-button>
            <el-button
              v-if="row.status === 'approved' && !row.converted_sales_order_id"
              link
              type="success"
              @click="handleConvert(row)"
            >
              {{ t('quotations.list.convertOrder') }}
            </el-button>
            <el-button
              v-if="canCancelQuotation(row.status)"
              v-permission="PERMISSIONS.QUOTATION_CANCEL"
              link
              type="danger"
              @click="handleCancel(row)"
            >
              {{ t('quotations.list.cancel') }}
            </el-button>
            <el-button link type="warning" @click="showTerms(row)">
              {{ t('quotations.list.terms') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :page-sizes="[10, 20, 50, 100]"
        :total="total"
        layout="total, sizes, prev, pager, next, jumper"
        :aria-label="t('quotations.list.paginationAriaLabel')"
        @current-change="onPageChange"
        @size-change="onSizeChange"
      />
    </el-card>

    <!-- 到期/过期报价弹窗（getExpiringQuotationList / getExpiredQuotationList） -->
    <el-dialog
      v-model="expiringVisible"
      class="document-large-dialog"
      :title="t('quotations.list.expiringSoon')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-table :data="expiringRows" border size="small" max-height="420">
        <el-table-column prop="quotation_no" :label="t('quotations.list.colNo')" min-width="150" />
        <el-table-column
          prop="customer_name"
          :label="t('quotations.list.colCustomer')"
          min-width="140"
        />
        <el-table-column prop="valid_until" label="有效期至" width="120" />
        <el-table-column prop="status" label="状态" width="100">
          <template #default="{ row }">{{ t(statusLabelKey(row.status)) }}</template>
        </el-table-column>
      </el-table>
    </el-dialog>

    <!-- 贸易条款查看/维护弹窗（getQuotationTerms / setQuotationTerms） -->
    <el-dialog
      v-model="termsVisible"
      class="document-large-dialog"
      :title="t('quotations.list.terms')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-table v-loading="termsLoading" :data="termsRows" border size="small">
        <el-table-column prop="term_type" label="条款类型" width="120" />
        <el-table-column prop="term_value" label="条款内容" min-width="220" />
        <el-table-column :label="t('common.action')" width="90">
          <template #default="{ row }">
            <el-button size="small" type="danger" link @click="removeTerm(row)">
              {{ t('common.delete') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
      <div style="display: flex; gap: 8px; margin-top: 12px">
        <el-input v-model="newTermType" placeholder="条款类型（如 PAYMENT）" style="width: 200px" />
        <el-input v-model="newTermContent" placeholder="条款内容" />
        <el-button type="primary" :loading="termsSaving" @click="addTerm">
          {{ t('common.save') }}
        </el-button>
      </div>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { formatDateOnly } from '@/utils';
import { statusLabelKey } from '@/utils/status-display';
// 报价单列表页脚本
// - 列表加载
// - 行操作：查看/复制为新单/编辑/转订单/取消
import { ref, reactive, computed, onMounted } from 'vue';
import { PERMISSIONS } from '@/constants/permissions';
import { logAuxLoadFailure } from '@/utils/logger';
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { Plus } from '@element-plus/icons-vue';
import { useTableApi } from '@/composables/useTableApi';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useCurrencyFormat } from '@/composables/useCurrencyFormat';
import {
  cancelQuotation,
  convertQuotation,
  getQuotationTerms,
  setQuotationTerms,
  getExpiringQuotationList,
  getExpiredQuotationList,
  QUOTATION_STATUS_TAG_TYPES,
  type QuotationResponseDto,
  type QuotationStatus,
  type CreateQuotationTermDto,
  type TermType,
} from '@/api/quotation';
import { canCancelQuotation, QUOTATION_STATUS_LABEL_KEYS } from '@/utils/quotation-status';
import { getCustomerList } from '@/api/customer';

/** el-tag 类型联合（与 element-plus TagProps.type 对齐） */
type TagType = '' | 'success' | 'warning' | 'info' | 'danger';

/** 计算状态对应的 el-tag 类型 */
function tagType(s: QuotationStatus): TagType {
  return (QUOTATION_STATUS_TAG_TYPES[s] || '') as TagType;
}

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const router = useRouter();
const customers = ref<Array<{ id: number; customer_name?: string; name?: string }>>([]);

const filters = reactive({
  keyword: '',
  customer_id: undefined as number | undefined,
  status: undefined as QuotationStatus | undefined,
});

// 报价列表数据由 useTableApi 统一取数；后端出参为 PaginatedResponse{items,total,page,page_size}
const {
  data: quotations,
  loading,
  page,
  pageSize,
  total,
  refresh: loadData,
  setQueryParam,
} = useTableApi<QuotationResponseDto>({
  url: '/quotations',
  // 后端 list_quotations 只输出 items；strictListKey 禁止旧 list 键误命中
  listKey: 'items',
  strictListKey: true,
  onError: (e: unknown) => {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(
        (e instanceof Error ? e.message : String(e)) || t('quotations.list.loadFailed')
      );
    }
  },
});

/** 同步筛选条件到 useTableApi.queryParams */
function syncQueryParams() {
  setQueryParam('keyword', filters.keyword.trim() || undefined);
  setQueryParam('customer_id', filters.customer_id);
  setQueryParam('status', filters.status);
}

/** 加载客户下拉 */
async function loadCustomers() {
  try {
    const res = await getCustomerList({ page: 1, page_size: 1000 });
    // 后端返回 PaginatedResponse { items, total }，兼容历史 list 字段
    const payload = res.data as {
      items?: Array<{ id: number; customer_name?: string; name?: string }>;
    } | null;
    if (!Array.isArray(payload?.items)) {
      throw new Error('[quotations] customer list response missing items');
    }
    customers.value = payload.items;
  } catch (error) {
    logAuxLoadFailure(t('quotations.list.customerLoadFailed'), error);
    customers.value = [];
  }
}

function handleSearch() {
  syncQueryParams();
  page.value = 1;
  loadData();
}

function handleReset() {
  filters.keyword = '';
  filters.customer_id = undefined;
  filters.status = undefined;
  handleSearch();
}

// ：分页变化（useTableApi 自动 watch 重载，此处无需手动调用）
function onPageChange(_p: number) {
  // useTableApi watch page 自动触发 refresh
}

function onSizeChange(s: number) {
  pageSize.value = s;
  page.value = 1;
}

function goDetail(row: QuotationResponseDto) {
  router.push(`/quotations/${row.id}`);
}

function goEdit(row: QuotationResponseDto) {
  router.push(`/quotations/${row.id}/edit`);
}

/**
 * 复制为新单：跳转新建页并以 query 携带源报价单 id（copyFrom），
 * 由 create.vue 复用"按 id 载入详情"逻辑预填表头与明细，但仍走新建态（isEdit=false），
 * 保存生成新单，不覆盖源单。可见性与"查看"一致（任意可载入详情的行均可复制）。
 */
function goCopy(row: QuotationResponseDto) {
  router.push({ path: '/quotations/new', query: { copyFrom: String(row.id) } });
}

async function handleCancel(row: QuotationResponseDto) {
  try {
    await ElMessageBox.confirm(
      t('quotations.list.cancelConfirmText', { no: row.quotation_no }),
      t('quotations.list.cancelConfirmTitle'),
      {
        type: 'warning',
      }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('quotations.list.handleCancel', error);
  }
  await cancelQuotation(row.id);
  ElMessage.success(t('quotations.list.cancelSuccess'));
  await loadData();
}

async function handleConvert(row: QuotationResponseDto) {
  try {
    await ElMessageBox.confirm(
      t('quotations.list.convertConfirmText', { no: row.quotation_no }),
      t('quotations.list.convertConfirmTitle'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('quotations.list.handleConvert', error);
  }
  const res = await convertQuotation(row.id);
  const order = res.data;
  ElMessage.success(t('quotations.list.convertSuccess', { id: order?.id }));
  if (order?.id) {
    router.push(`/sales/orders/${order.id}`);
  } else {
    loadData();
  }
}

/** 金额格式化（保留 2 位 + 千分位）：后端 rust_decimal 出参形态是 JSON 十进制字符串，须经 utils/money 归一后展示 */
const { loadCurrencies, formatAmount } = useCurrencyFormat();

// ：useTableApi 构造时自动初始加载列表，onMounted 仅加载客户下拉
onMounted(() => {
  void loadCurrencies();
  loadCustomers();
});

// 贸易条款维护（getQuotationTerms / setQuotationTerms）
const termsVisible = ref(false);
const termsLoading = ref(false);
const termsSaving = ref(false);
const termsRows = ref<Array<Record<string, unknown>>>([]);
const currentQuotationId = ref<number | null>(null);
const newTermType = ref('');
const newTermContent = ref('');

const showTerms = async (row: QuotationResponseDto) => {
  currentQuotationId.value = row.id;
  termsVisible.value = true;
  termsLoading.value = true;
  try {
    const res = await getQuotationTerms(row.id);
    termsRows.value = (res.data as unknown as Array<Record<string, unknown>>) || [];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    termsLoading.value = false;
  }
};

/** 将条款行/表单输入映射为后端 CreateQuotationTermDto（sequence 按顺序重排） */
const mapTermDto = (row: Record<string, unknown>, idx: number): CreateQuotationTermDto => ({
  term_type: String(row.term_type || '') as TermType,
  term_key: String(row.term_key ?? row.term_type ?? ''),
  term_value: String(row.term_value ?? row.content ?? ''),
  sequence: idx + 1,
});

const addTerm = async () => {
  if (!currentQuotationId.value) return;
  if (!newTermType.value.trim() || !newTermContent.value.trim()) {
    ElMessage.warning(t('quotations.list.termRequired'));
    return;
  }
  termsSaving.value = true;
  try {
    const newTerm: CreateQuotationTermDto = {
      term_type: newTermType.value.trim() as TermType,
      term_key: newTermType.value.trim(),
      term_value: newTermContent.value.trim(),
      sequence: termsRows.value.length + 1,
    };
    await setQuotationTerms(currentQuotationId.value, [
      ...termsRows.value.map((row, idx) => mapTermDto(row, idx)),
      newTerm,
    ]);
    ElMessage.success(t('common.success'));
    newTermType.value = '';
    newTermContent.value = '';
    const res = await getQuotationTerms(currentQuotationId.value);
    termsRows.value = (res.data as unknown as Array<Record<string, unknown>>) || [];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    termsSaving.value = false;
  }
};

const removeTerm = async (row: Record<string, unknown>) => {
  if (!currentQuotationId.value) return;
  const remain = (termsRows.value as Array<{ id?: number }>).filter(r => r.id !== row.id);
  termsSaving.value = true;
  try {
    await setQuotationTerms(
      currentQuotationId.value,
      remain.map((r, idx) => mapTermDto(r, idx))
    );
    ElMessage.success(t('common.success'));
    termsRows.value = remain as unknown as Array<Record<string, unknown>>;
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    termsSaving.value = false;
  }
};

// 到期/过期报价查询（弹窗展示，用于催单提醒）
const expiringVisible = ref(false);
const expiringRows = ref<QuotationResponseDto[]>([]);
const showExpiring = async (expired: boolean) => {
  expiringVisible.value = true;
  expiringRows.value = [];
  try {
    const res = expired ? await getExpiredQuotationList() : await getExpiringQuotationList();
    const d = res.data as unknown;
    if (!Array.isArray(d)) {
      throw new Error('[quotations] expiring/expired response must be an array');
    }
    expiringRows.value = d as QuotationResponseDto[];
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  }
};
</script>

<style scoped>
.quotation-list {
  padding: 16px;
}
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.title {
  font-size: 20px;
  font-weight: 600;
}
.filter-form {
  margin-bottom: 16px;
}

.quotation-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.quotation-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.quotation-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.quotation-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.quotation-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.quotation-mobile .field-emphasis dd {
  font-weight: 500;
}

.quotation-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.quotation-mobile .card-actions .el-button {
  margin: 0;
}
</style>
