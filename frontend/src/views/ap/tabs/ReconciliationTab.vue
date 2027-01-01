<!--
  ReconciliationTab.vue - 对账管理 Tab
  来源：原 ap/index.vue 中 对账管理 tab 内容
  拆分日期：2026-06-15 B3-1
-->
<template>
  <div class="reconciliation-tab">
    <div class="page-header">
      <h2 class="page-title">{{ $t('apModule.reconciliation.title') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="generateReconciliation()">
          <el-icon><Plus /></el-icon> {{ $t('apModule.reconciliation.generate') }}
        </el-button>
        <el-button :loading="autoReconciling" @click="handleAutoReconcile">
          {{ $t('apModule.reconciliation.autoReconcile') }}
        </el-button>
        <el-button @click="showSummary">{{ $t('apModule.reconciliation.summary') }}</el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <!-- 手机卡片（与 BPM 审批手机卡片同断点同范式） -->
      <section v-if="isPhone" v-loading="reconciliationLoading" class="ap-recon-mobile">
        <ul class="card-list" :aria-label="$t('apModule.reconciliation.listAria')">
          <li v-for="row in reconciliations" :key="row.id" class="card-item">
            <dl class="card-fields">
              <div class="field-emphasis">
                <dt>{{ $t('apModule.reconciliation.reconciliationNo') }}</dt>
                <dd>{{ row.reconciliation_no }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.supplier') }}</dt>
                <dd>{{ row.supplier_name ?? '-' }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.startDate') }}</dt>
                <dd>{{ row.start_date ? formatDateOnly(String(row.start_date)) : '' }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.endDate') }}</dt>
                <dd>{{ row.end_date ? formatDateOnly(String(row.end_date)) : '' }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.invoiceAmount') }}</dt>
                <dd>{{ formatDecimalSafe(row.total_invoice) }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.paymentAmount') }}</dt>
                <dd>{{ formatDecimalSafe(row.total_payment) }}</dd>
              </div>
              <div>
                <dt>{{ $t('apModule.reconciliation.difference') }}</dt>
                <dd :class="{ 'text-red': Number(reconciliationDifference(row)) !== 0 }">
                  {{ formatDecimalSafe(reconciliationDifference(row)) }}
                </dd>
              </div>
              <div>
                <dt>{{ $t('common.status') }}</dt>
                <dd>
                  <el-tag
                    :type="getReconciliationStatusType(row.reconciliation_status)"
                    size="small"
                  >
                    {{ getReconciliationStatusLabel(row.reconciliation_status) }}
                  </el-tag>
                </dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button
                v-if="row.reconciliation_status === 'PENDING'"
                type="success"
                @click="confirmReconciliation(row as unknown as APReconciliation)"
              >
                {{ $t('apModule.reconciliation.confirm') }}
              </el-button>
              <el-button
                v-if="row.reconciliation_status === 'PENDING'"
                type="warning"
                @click="disputeReconciliation(row as unknown as APReconciliation)"
              >
                {{ $t('apModule.reconciliation.dispute') }}
              </el-button>
              <el-button @click="showReconciliationDetail(row as APReconciliation)">
                {{ $t('common.detail') }}
              </el-button>
            </div>
          </li>
        </ul>
        <ElEmpty
          v-if="!reconciliationLoading && reconciliations.length === 0"
          :description="$t('components.v2Table.empty')"
        />
      </section>
      <el-table
        v-else
        v-loading="reconciliationLoading"
        :data="reconciliations"
        stripe
        :aria-label="$t('apModule.reconciliation.listAria')"
      >
        <el-table-column
          prop="reconciliation_no"
          :label="$t('apModule.reconciliation.reconciliationNo')"
          width="140"
        />
        <el-table-column
          prop="supplier_name"
          :label="$t('apModule.reconciliation.supplier')"
          width="150"
        />
        <el-table-column
          prop="start_date"
          :label="$t('apModule.reconciliation.startDate')"
          width="120"
          :formatter="formatDateOnlyCell"
        />
        <el-table-column
          prop="end_date"
          :label="$t('apModule.reconciliation.endDate')"
          width="120"
          :formatter="formatDateOnlyCell"
        />
        <el-table-column
          :label="$t('apModule.reconciliation.invoiceAmount')"
          width="120"
          align="right"
        >
          <template #default="{ row }">
            {{ formatDecimalSafe(row.total_invoice) }}
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('apModule.reconciliation.paymentAmount')"
          width="120"
          align="right"
        >
          <template #default="{ row }">
            {{ formatDecimalSafe(row.total_payment) }}
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('apModule.reconciliation.difference')"
          width="100"
          align="right"
        >
          <template #default="{ row }">
            <span :class="{ 'text-red': Number(reconciliationDifference(row)) !== 0 }">
              {{ formatDecimalSafe(reconciliationDifference(row)) }}
            </span>
          </template>
        </el-table-column>
        <el-table-column prop="status" :label="$t('common.status')" width="100" align="center">
          <template #default="{ row }">
            <el-tag :type="getReconciliationStatusType(row.reconciliation_status)" size="small">
              {{ getReconciliationStatusLabel(row.reconciliation_status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('common.operation')"
          width="150"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              v-if="row.reconciliation_status === 'PENDING'"
              type="success"
              link
              size="small"
              @click="confirmReconciliation(row as unknown as APReconciliation)"
              >{{ $t('apModule.reconciliation.confirm') }}</el-button
            >
            <el-button
              v-if="row.reconciliation_status === 'PENDING'"
              type="warning"
              link
              size="small"
              @click="disputeReconciliation(row as unknown as APReconciliation)"
              >{{ $t('apModule.reconciliation.dispute') }}</el-button
            >
            <el-button size="small" link @click="showReconciliationDetail(row as APReconciliation)">
              {{ $t('common.detail') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="reconciliationDialogVisible"
      class="document-large-dialog"
      :title="$t('apModule.reconciliation.generateTitle')"
      :width="isPhone ? '95%' : '1280px'"
      :aria-label="$t('apModule.reconciliation.generateAria')"
    >
      <el-form
        :model="reconciliationForm"
        label-width="100px"
        :aria-label="$t('apModule.reconciliation.generateFormAria')"
      >
        <el-form-item :label="$t('apModule.reconciliation.supplier')" required>
          <el-select
            v-model="reconciliationForm.supplier_id"
            :placeholder="$t('apModule.reconciliation.supplierPlaceholder')"
            style="width: 100%"
          >
            <el-option v-for="s in suppliers" :key="s.id" :label="s.supplier_name" :value="s.id" />
          </el-select>
        </el-form-item>
        <el-form-item :label="$t('apModule.reconciliation.startDate')" required>
          <el-date-picker
            v-model="reconciliationForm.start_date"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
        <el-form-item :label="$t('apModule.reconciliation.endDate')" required>
          <el-date-picker
            v-model="reconciliationForm.end_date"
            type="date"
            value-format="YYYY-MM-DD"
            style="width: 100%"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="reconciliationDialogVisible = false">{{
          $t('common.cancel')
        }}</el-button>
        <el-button type="primary" @click="submitReconciliation">{{
          $t('apModule.reconciliation.generate')
        }}</el-button>
      </template>
    </el-dialog>

    <!-- 自动对账汇总弹窗 -->
    <el-dialog
      v-model="summaryVisible"
      class="document-large-dialog"
      :title="$t('apModule.reconciliation.summary')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="summaryRow" :column="2" border>
        <el-descriptions-item label="对账单总数">{{ summaryRow.total ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="已确认">{{ summaryRow.confirmed ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="待确认">{{ summaryRow.pending ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="争议">{{ summaryRow.disputed ?? 0 }}</el-descriptions-item>
        <el-descriptions-item label="发票总额" :span="2">
          {{
            Number(summaryRow.total_invoice ?? 0).toLocaleString('zh-CN', {
              minimumFractionDigits: 2,
            })
          }}
        </el-descriptions-item>
        <el-descriptions-item label="付款总额" :span="2">
          {{
            Number(summaryRow.total_payment ?? 0).toLocaleString('zh-CN', {
              minimumFractionDigits: 2,
            })
          }}
        </el-descriptions-item>
      </el-descriptions>
    </el-dialog>

    <!-- 对账单详情弹窗 -->
    <el-dialog
      v-model="detailVisible"
      class="document-large-dialog"
      :title="$t('apModule.reconciliation.detailTitle')"
      :width="isPhone ? '95%' : '1280px'"
      :aria-label="$t('apModule.reconciliation.detailAria')"
    >
      <el-descriptions v-if="detailRow" :column="2" border>
        <el-descriptions-item :label="$t('apModule.reconciliation.reconciliationNo')">
          {{ detailRow.reconciliation_no }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.supplier')">
          {{ detailRow.supplier_name ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.startDate')">
          {{ formatDateOnly(String(detailRow.start_date)) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.endDate')">
          {{ formatDateOnly(String(detailRow.end_date)) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.openingBalance')">
          {{ formatDecimalSafe(detailRow.opening_balance) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.invoiceAmount')">
          {{ formatDecimalSafe(detailRow.total_invoice) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.paymentAmount')">
          {{ formatDecimalSafe(detailRow.total_payment) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.closingBalance')">
          {{ formatDecimalSafe(detailRow.closing_balance) }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('common.status')">
          <el-tag :type="getReconciliationStatusType(detailRow.reconciliation_status)" size="small">
            {{ getReconciliationStatusLabel(detailRow.reconciliation_status) }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.notes')">
          {{ detailRow.notes ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.disputedReason')">
          {{ detailRow.disputed_reason ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.pieceNo')">
          {{ detailRow.piece_no ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.batchNo')">
          {{ detailRow.batch_no ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="$t('apModule.reconciliation.dyeLotNo')">
          {{ detailRow.dye_lot_no ?? '-' }}
        </el-descriptions-item>
      </el-descriptions>
      <template #footer>
        <el-button @click="detailVisible = false">{{ $t('common.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
function formatDateOnlyCell(_row: unknown, _column: unknown, cellValue: unknown): string {
  return cellValue ? formatDateOnly(String(cellValue)) : '';
}

import { formatDateOnly } from '@/utils';
import { ref, reactive, onMounted, computed } from 'vue';
import { formatDecimalSafe } from '@/utils/money';
import { logger } from '@/utils/logger';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, ElEmpty } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { Plus } from '@element-plus/icons-vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import {
  getAPReconciliationList,
  getAPReconciliation,
  autoReconcileAllAP,
  generateAPReconciliation,
  confirmAPReconciliation,
  disputeAPReconciliation,
  type APReconciliation,
} from '@/api/ap-reconciliation';
import type { Supplier } from '@/api/supplier';

const { t } = useI18n({ useScope: 'global' });

// 手机卡片断点（与 BPM 审批手机卡片同断点）
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const reconciliations = ref<APReconciliation[]>([]);
const reconciliationLoading = ref(false);
const suppliers = ref<Supplier[]>([]);

const getReconciliationStatusType = (status: string) => {
  const map: Record<string, string> = {
    PENDING: 'warning',
    CONFIRMED: 'success',
    DISPUTED: 'danger',
  };
  return map[status] || 'info';
};

const getReconciliationStatusLabel = (status: string) => {
  const keyMap: Record<string, string> = {
    PENDING: 'apModule.reconciliation.statusPending',
    CONFIRMED: 'apModule.reconciliation.statusConfirmed',
    DISPUTED: 'apModule.reconciliation.statusDisputed',
  };
  const key = keyMap[status];
  return key ? t(key) : status;
};

const reconciliationDifference = (row: APReconciliation): string => {
  // 差异列取后端期末余额 closing_balance（= 期初 + 本期发票 - 本期付款）
  return row.closing_balance;
};

const fetchReconciliations = async () => {
  reconciliationLoading.value = true;
  try {
    const res = await getAPReconciliationList();
    // 后端以 PaginatedResponse::new 构造，api 层已定型
    // ApiResponse<PaginatedResponse<APReconciliation>>：分页唯一承载键是 items，
    // 不再试探 list，缺键即显式判红。
    const payload = res.data as { items?: APReconciliation[] } | undefined;
    if (!Array.isArray(payload?.items)) {
      throw new Error(
        `应付对账列表出参缺少 items 数组，实际：${JSON.stringify(payload).slice(0, 200)}`
      );
    }
    reconciliations.value = payload.items;
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('apModule.reconciliation.fetchListFailed'));
    }
  } finally {
    reconciliationLoading.value = false;
  }
};

const reconciliationDialogVisible = ref(false);
const reconciliationForm = reactive({
  supplier_id: undefined as number | undefined,
  start_date: '',
  end_date: '',
});

const generateReconciliation = () => {
  reconciliationForm.supplier_id = undefined;
  reconciliationForm.start_date = '';
  reconciliationForm.end_date = '';
  reconciliationDialogVisible.value = true;
};

const submitReconciliation = async () => {
  if (
    !reconciliationForm.supplier_id ||
    !reconciliationForm.start_date ||
    !reconciliationForm.end_date
  ) {
    ElMessage.warning(t('apModule.reconciliation.pleaseFillComplete'));
    return;
  }
  try {
    await generateAPReconciliation({
      supplier_id: reconciliationForm.supplier_id,
      start_date: reconciliationForm.start_date,
      end_date: reconciliationForm.end_date,
    });
    ElMessage.success(t('apModule.reconciliation.generateSuccess'));
    reconciliationDialogVisible.value = false;
    fetchReconciliations();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('apModule.reconciliation.generateFailed'));
    }
  }
};

const confirmReconciliation = async (row: APReconciliation) => {
  try {
    await ElMessageBox.confirm(
      t('apModule.reconciliation.confirmConfirm'),
      t('apModule.reconciliation.confirmTitle'),
      { type: 'info' }
    );
    await confirmAPReconciliation(row.id);
    ElMessage.success(t('apModule.reconciliation.confirmSuccess'));
    fetchReconciliations();
  } catch (e) {
    if (!isDialogDismissal(e)) {
      const err = e as { message?: string };
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(err.message || t('common.failed'));
      }
    }
  }
};

const disputeReconciliation = async (row: APReconciliation) => {
  try {
    const { value } = await ElMessageBox.prompt(
      t('apModule.reconciliation.disputePrompt'),
      t('apModule.reconciliation.disputeTitle'),
      {
        inputPattern: /.+/,
        inputErrorMessage: t('apModule.reconciliation.disputePrompt'),
      }
    );
    await disputeAPReconciliation(row.id, value);
    ElMessage.success(t('apModule.reconciliation.disputeSubmitted'));
    fetchReconciliations();
  } catch (e) {
    if (!isDialogDismissal(e)) {
      const err = e as { message?: string };
      if (!isGlobalErrorShown(e)) {
        ElMessage.error(err.message || t('common.failed'));
      }
    }
  }
};

// 自动对账：后端匹配发票与付款生成对账单
const autoReconciling = ref(false);
const handleAutoReconcile = async () => {
  try {
    await ElMessageBox.confirm(
      t('apModule.reconciliation.autoReconcileConfirm'),
      t('apModule.reconciliation.autoReconcile'),
      { type: 'info' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('ap.ReconciliationTab.handleAutoReconcile', error);
  }
  autoReconciling.value = true;
  try {
    // 后端契约：/ap/reconciliations/auto 需要日期范围，默认覆盖近 90 天
    const end = new Date();
    const start = new Date(end.getTime() - 90 * 24 * 60 * 60 * 1000);
    await autoReconcileAllAP({
      start_date: start.toISOString().split('T')[0],
      end_date: end.toISOString().split('T')[0],
    });
    ElMessage.success(t('apModule.reconciliation.autoReconcileSuccess'));
    fetchReconciliations();
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
  } finally {
    autoReconciling.value = false;
  }
};

// 对账汇总统计
const summaryVisible = ref(false);
const summaryRow = ref<Record<string, number> | null>(null);
const showSummary = async () => {
  try {
    // 后端汇总接口按供应商维度返回，这里按对账单状态在客户端聚合展示
    if (reconciliations.value.length === 0) await fetchReconciliations();
    const list = reconciliations.value;
    summaryRow.value = {
      total: list.length,
      confirmed: list.filter(r => r.reconciliation_status === 'CONFIRMED').length,
      pending: list.filter(r => r.reconciliation_status === 'PENDING').length,
      disputed: list.filter(r => r.reconciliation_status === 'DISPUTED').length,
      total_invoice: list.reduce((s, r) => s + Number(r.total_invoice ?? 0), 0),
      total_payment: list.reduce((s, r) => s + Number(r.total_payment ?? 0), 0),
    };
  } catch (e) {
    const err = e as { message?: string };
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(err.message || t('common.failed'));
    }
    return;
  }
  summaryVisible.value = true;
};

// 对账详情（行操作调用，弹窗展示）
const detailVisible = ref(false);
const detailRow = ref<APReconciliation | null>(null);
const showReconciliationDetail = async (row: APReconciliation) => {
  try {
    const res = await getAPReconciliation(row.id);
    const data = res.data as APReconciliation | undefined;
    if (!data || typeof data.reconciliation_no !== 'string') {
      throw new Error(t('apModule.reconciliation.detailFailed'));
    }
    detailRow.value = data;
  } catch (error) {
    logger.error(t('apModule.reconciliation.detailFailed'), error);
    const err = error as { message?: string };
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(err.message || t('apModule.reconciliation.detailFailed'));
    }
    return;
  }
  detailVisible.value = true;
};

defineExpose({ refresh: fetchReconciliations });

onMounted(() => {
  fetchReconciliations();
  suppliers.value = [];
});
</script>

<style scoped>
/* 手机卡片（范式与 BPM 审批手机卡片一致） */
.ap-recon-mobile {
  min-width: 0;
}
.card-list {
  display: grid;
  gap: 16px;
  padding: 0;
  margin: 0 0 16px;
  list-style: none;
}
.card-item {
  min-width: 0;
  padding: 12px;
  border: 1px solid var(--el-border-color);
  border-radius: var(--el-border-radius-base);
  background: var(--el-bg-color);
}
.card-fields {
  display: grid;
  gap: 12px;
  margin: 0 0 16px;
}
.card-fields > div {
  min-width: 0;
}
.card-fields dt {
  color: var(--el-text-color-regular);
  font-size: 14px;
  line-height: 1.5;
}
.card-fields dd {
  margin: 4px 0 0;
  color: var(--el-text-color-primary);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.field-emphasis dd {
  font-weight: 600;
}
.card-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.card-actions .el-button {
  min-height: 44px;
  min-width: 44px;
  height: auto;
  margin: 0;
  padding: 8px;
  white-space: normal;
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
.text-red {
  color: var(--bx-color-danger);
}
</style>
