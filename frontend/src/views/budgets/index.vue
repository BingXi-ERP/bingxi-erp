<template>
  <div class="budgets-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('budgets.page.title') }}</h2>
        <div class="header-actions">
          <el-select
            v-model="queryStatus"
            :placeholder="t('budgets.page.filterStatusPlaceholder')"
            clearable
            style="width: 140px"
            @change="handleFilter"
          >
            <el-option
              v-for="(label, key) in statusTextMap"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
          <el-input
            v-model="queryItemType"
            :placeholder="t('budgets.page.filterTypePlaceholder')"
            clearable
            style="width: 140px"
            @keyup.enter="handleFilter"
            @clear="handleFilter"
          />
          <el-button type="primary" @click="handleCreate">{{ t('budgets.page.create') }}</el-button>
        </div>
      </div>

      <el-table v-loading="loading" :data="budgetList" border row-key="id">
        <el-table-column type="expand">
          <template #default="{ row }">
            <div class="approval-records">
              <div class="approval-records-header">
                <span>{{ t('budgets.page.approvalRecords') }}</span>
                <el-button size="small" link type="primary" @click="loadVersions(row)">
                  {{ t('budgets.page.refresh') }}
                </el-button>
              </div>
              <el-table
                v-loading="versionLoadingMap[row.id]"
                :data="versionMap[row.id] ?? []"
                size="small"
                border
              >
                <el-table-column
                  prop="version_no"
                  :label="t('budgets.page.colVersionNo')"
                  min-width="120"
                />
                <el-table-column
                  prop="version_name"
                  :label="t('budgets.page.colVersionName')"
                  min-width="140"
                />
                <el-table-column
                  prop="total_amount"
                  :label="t('budgets.page.colTotalAmount')"
                  width="130"
                  align="right"
                />
                <el-table-column
                  prop="status"
                  :label="t('budgets.page.colStatus')"
                  width="100"
                  align="center"
                >
                  <template #default="{ row: version }">
                    <el-tag :type="versionStatusTagMap[version.status] ?? 'info'">
                      {{ versionStatusTextMap[version.status] ?? t('budgets.page.unknownStatus') }}
                    </el-tag>
                  </template>
                </el-table-column>
                <el-table-column
                  prop="change_reason"
                  :label="t('budgets.page.colChangeReason')"
                  min-width="140"
                  show-overflow-tooltip
                >
                  <template #default="{ row: version }">{{
                    version.change_reason || '-'
                  }}</template>
                </el-table-column>
                <el-table-column
                  prop="approved_by"
                  :label="t('budgets.page.colApprovedBy')"
                  width="90"
                  align="center"
                >
                  <template #default="{ row: version }">{{ version.approved_by ?? '-' }}</template>
                </el-table-column>
                <el-table-column
                  prop="approved_at"
                  :label="t('budgets.page.colApprovedAt')"
                  min-width="160"
                >
                  <template #default="{ row: version }">{{ version.approved_at || '-' }}</template>
                </el-table-column>
              </el-table>
            </div>
          </template>
        </el-table-column>
        <el-table-column prop="item_code" :label="t('budgets.page.colItemCode')" min-width="140">
          <template #default="{ row }">{{ row.item_code || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="item_name"
          :label="t('budgets.page.colItemName')"
          min-width="150"
          show-overflow-tooltip
        />
        <el-table-column
          prop="item_type"
          :label="t('budgets.page.colItemType')"
          width="110"
          align="center"
        >
          <template #default="{ row }">{{ row.item_type || '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="budget_year"
          :label="t('budgets.page.colBudgetYear')"
          width="90"
          align="center"
        >
          <template #default="{ row }">{{ row.budget_year ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="planned_amount"
          :label="t('budgets.page.colPlannedAmount')"
          width="130"
          align="right"
        >
          <template #default="{ row }">{{ row.planned_amount ?? '-' }}</template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="t('budgets.page.colStatus')"
          width="100"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="statusTagMap[row.status as BudgetItemStatus] ?? 'info'">
              {{ statusTextMap[row.status as BudgetItemStatus] ?? t('budgets.page.unknownStatus') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="remark"
          :label="t('budgets.page.colRemark')"
          min-width="130"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{ row.remark || '-' }}</template>
        </el-table-column>
        <el-table-column
          :label="t('budgets.page.operation')"
          width="240"
          :fixed="isPhone ? false : 'right'"
        >
          <template #default="{ row }">
            <el-button
              v-for="action in getNextActions(row)"
              :key="action.key"
              size="small"
              link
              :type="action.danger ? 'danger' : 'primary'"
              @click="runAction(action, row)"
            >
              {{ t(`budgets.actions.${action.label}`) }}
            </el-button>
            <el-button
              v-if="canDelete(row)"
              size="small"
              link
              type="danger"
              @click="handleDelete(row)"
            >
              {{ t('budgets.page.delete') }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :total="total"
        :page-sizes="[10, 20, 50]"
        layout="total, sizes, prev, pager, next"
        style="margin-top: 16px; justify-content: flex-end"
        @current-change="loadList"
        @size-change="handleFilter"
      />
    </el-card>

    <el-dialog
      v-model="createVisible"
      class="document-large-dialog"
      :title="t('budgets.page.createDialogTitle')"
      :width="isPhone ? '95%' : '1280px'"
      @close="resetForm"
    >
      <el-form
        ref="formRef"
        :model="formData"
        :rules="formRules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('budgets.form.planId')" prop="plan_id">
          <el-select
            v-model="formData.plan_id"
            :placeholder="t('budgets.form.planIdPlaceholder')"
            filterable
            style="width: 100%"
          >
            <el-option
              v-for="plan in planList"
              :key="plan.id"
              :label="`${plan.plan_no} - ${plan.plan_name}`"
              :value="plan.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('budgets.page.colItemName')" prop="item_name">
          <el-input
            v-model="formData.item_name"
            :placeholder="t('budgets.page.requiredPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('budgets.page.colItemCode')" prop="item_code">
          <el-input
            v-model="formData.item_code"
            :placeholder="t('budgets.page.formItemCodePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('budgets.page.formItemType')" prop="item_type">
          <el-input
            v-model="formData.item_type"
            :placeholder="t('budgets.page.formItemTypePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('budgets.page.formBudgetYear')" prop="budget_year">
          <el-input v-model="formData.budget_year" inputmode="numeric" style="width: 100%" />
        </el-form-item>
        <el-form-item :label="t('budgets.page.colPlannedAmount')" prop="planned_amount">
          <el-input
            v-model="formData.planned_amount"
            inputmode="decimal"
            style="width: 100%"
            :placeholder="t('budgets.page.requiredPlaceholder')"
            :min="0"
            :precision="2"
          />
        </el-form-item>
        <el-form-item :label="t('budgets.page.colRemark')" prop="remark">
          <el-input v-model="formData.remark" type="textarea" :rows="2" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="submitCreate">{{
          t('common.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="detailVisible"
      class="document-large-dialog"
      :title="t('budgets.page.detailTitle')"
      :width="isPhone ? '95%' : '1280px'"
    >
      <el-descriptions v-if="detailRow" :column="isPhone ? 1 : 2" border>
        <el-descriptions-item :label="t('budgets.page.colItemCode')">{{
          detailRow.item_code || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colItemName')">{{
          detailRow.item_name
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colItemType')">{{
          detailRow.item_type || '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colBudgetYear')">{{
          detailRow.budget_year ?? '-'
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colPlannedAmount')">{{
          detailRow.planned_amount
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colStatus')">
          <el-tag :type="statusTagMap[detailRow.status] ?? 'info'">
            {{ statusTextMap[detailRow.status] ?? t('budgets.page.unknownStatus') }}
          </el-tag>
        </el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colLevel')">{{
          detailRow.level
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colAccountSubjectId')">
          {{ detailRow.account_subject_id ?? '-' }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colCreatedAt')">{{
          formatDateTime(detailRow.created_at)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colUpdatedAt')">{{
          formatDateTime(detailRow.updated_at)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('budgets.page.colRemark')" :span="2">{{
          detailRow.remark || '-'
        }}</el-descriptions-item>
      </el-descriptions>
      <template #footer>
        <el-button @click="detailVisible = false">{{ t('common.close') }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import { msg } from '@/utils/message';
import { formatDateTime } from '@/utils';
import { computed, onMounted, reactive, ref } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { ElMessage, ElMessageBox } from 'element-plus';
import type { FormInstance, FormRules } from 'element-plus';
import { numberInputRules } from '@/utils/number-input';
import { useI18n } from 'vue-i18n';
import {
  getBudgetItemList,
  getBudgetDetail,
  createBudgetItem,
  submitBudget,
  approveBudgetRecord,
  rejectBudget,
  deleteBudget,
  getBudgetVersions,
  getBudgetPlanList,
  type BudgetItem,
  type BudgetItemStatus,
  type BudgetVersion,
  type BudgetPlan,
} from '@/api/budget';
import { logAuxLoadFailure } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const statusTextMap: Record<BudgetItemStatus, string> = {
  draft: t('budgets.status.draft'),
  pending: t('budgets.status.pending'),
  approved: t('budgets.status.approved'),
  rejected: t('budgets.status.rejected'),
  active: t('budgets.status.active'),
};

const statusTagMap: Record<
  BudgetItemStatus,
  'info' | 'warning' | 'primary' | 'success' | 'danger'
> = {
  draft: 'info',
  pending: 'warning',
  approved: 'success',
  rejected: 'danger',
  active: 'primary',
};

const versionStatusTextMap: Record<string, string> = {
  draft: t('budgets.versionStatus.draft'),
  approved: t('budgets.versionStatus.approved'),
};

const versionStatusTagMap: Record<string, 'info' | 'success'> = {
  draft: 'info',
  approved: 'success',
};

interface StatusAction {
  key: 'submit' | 'approve' | 'reject' | 'detail';
  label: string;
  danger?: boolean;
}

/** 审批链：draft 提交审批 → pending 审批/驳回 → approved / rejected */
const nextActionMap: Record<BudgetItemStatus, StatusAction[]> = {
  draft: [
    { key: 'detail', label: 'detail' },
    { key: 'submit', label: 'submit' },
  ],
  pending: [
    { key: 'detail', label: 'detail' },
    { key: 'approve', label: 'approve' },
    { key: 'reject', label: 'reject', danger: true },
  ],
  approved: [{ key: 'detail', label: 'detail' }],
  rejected: [
    { key: 'detail', label: 'detail' },
    { key: 'approve', label: 'approve' },
  ],
  active: [{ key: 'detail', label: 'detail' }],
};

const loading = ref(false);
const submitLoading = ref(false);
const budgetList = ref<BudgetItem[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const queryStatus = ref('');
const queryItemType = ref('');
const createVisible = ref(false);
const detailVisible = ref(false);
const detailRow = ref<BudgetItem | null>(null);
const formRef = ref<FormInstance>();

/** 预算方案列表（创建预算明细时必选所属方案） */
const planList = ref<BudgetPlan[]>([]);

/** 审批记录子表数据：按预算 id 缓存版本审批历史 */
const versionMap = ref<Record<number, BudgetVersion[]>>({});
const versionLoadingMap = ref<Record<number, boolean>>({});

const formData = reactive<{
  item_name: string;
  item_code: string;
  item_type: string;
  plan_id: number | undefined;
  budget_year: string;
  planned_amount: string;
  remark: string;
}>({
  item_name: '',
  item_code: '',
  item_type: '',
  plan_id: undefined,
  budget_year: '',
  planned_amount: '',
  remark: '',
});

const formRules: FormRules = {
  item_name: [{ required: true, message: t('budgets.form.itemNameRequired'), trigger: 'blur' }],
  planned_amount: numberInputRules({
    label: t('budgets.form.plannedAmount'),
    required: true,
    min: 0,
    precision: 2,
    messages: { empty: t('budgets.form.plannedAmountEmpty') },
  }),
  budget_year: numberInputRules({
    label: t('budgets.form.budgetYear'),
    min: 2000,
    max: 2100,
    integer: true,
  }),
  plan_id: [{ required: true, message: t('budgets.form.planIdPlaceholder'), trigger: 'change' }],
};

const loadVersions = async (row: BudgetItem) => {
  versionLoadingMap.value = { ...versionLoadingMap.value, [row.id]: true };
  try {
    const res = await getBudgetVersions(row.id);
    const versions = Array.isArray(res.data)
      ? res.data
      : ((res.data as { items?: BudgetVersion[] } | null)?.items ?? []);
    versionMap.value = { ...versionMap.value, [row.id]: versions };
  } catch (error: unknown) {
    versionMap.value = { ...versionMap.value, [row.id]: [] };
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice28');
    }
  } finally {
    versionLoadingMap.value = { ...versionLoadingMap.value, [row.id]: false };
  }
};

/** 响应解包防御：兼容数组 / { items } 分页包装，避免 el-table "r is not iterable" */
const unwrapList = (payload: unknown): BudgetItem[] => {
  if (Array.isArray(payload)) return payload;
  const paged = payload as { items?: BudgetItem[] } | null;
  return paged?.items ?? [];
};

const loadList = async () => {
  loading.value = true;
  try {
    const res = await getBudgetItemList({
      page: page.value,
      page_size: pageSize.value,
      status: queryStatus.value || undefined,
      item_type: queryItemType.value || undefined,
    });
    budgetList.value = unwrapList(res.data);
    total.value =
      res.data && !Array.isArray(res.data) ? (res.data.total ?? 0) : budgetList.value.length;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice39');
    }
  } finally {
    loading.value = false;
  }
};

const handleFilter = () => {
  page.value = 1;
  loadList();
};

const getNextActions = (row: BudgetItem): StatusAction[] =>
  nextActionMap[row.status as BudgetItemStatus] ?? [];

const runAction = async (action: StatusAction, row: BudgetItem) => {
  try {
    if (action.key === 'detail') {
      const res = await getBudgetDetail(row.id);
      detailRow.value = res.data ?? row;
      detailVisible.value = true;
      return;
    }
    if (action.key === 'approve') {
      const { value } = await ElMessageBox.prompt(
        t('budgets.confirm.approvePrompt', { itemName: row.item_name }),
        t('budgets.confirm.approveTitle'),
        {
          confirmButtonText: t('budgets.confirm.approveButton'),
          cancelButtonText: t('common.cancel'),
          inputPlaceholder: t('budgets.confirm.approvePlaceholder'),
        }
      );
      await approveBudgetRecord(row.id, value || undefined);
    } else if (action.key === 'reject') {
      const { value } = await ElMessageBox.prompt(
        t('budgets.confirm.rejectPrompt', { itemName: row.item_name }),
        t('budgets.confirm.rejectTitle'),
        {
          confirmButtonText: t('budgets.confirm.rejectButton'),
          cancelButtonText: t('common.cancel'),
          inputPlaceholder: t('budgets.confirm.rejectPlaceholder'),
        }
      );
      await rejectBudget(row.id, value || undefined);
    } else {
      await ElMessageBox.confirm(
        t('budgets.confirm.submitPrompt', { itemName: row.item_name }),
        t('budgets.confirm.submitTitle'),
        {
          confirmButtonText: t('budgets.confirm.submitButton'),
          cancelButtonText: t('common.cancel'),
          type: 'warning',
        }
      );
      await submitBudget(row.id);
    }
    ElMessage.success(
      t('budgets.message.actionSuccess', {
        action: t(`budgets.actions.${action.label}`),
      })
    );
    await loadList();
  } catch (error) {
    if (isDialogDismissal(error)) return;
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        t('budgets.message.actionFailed', {
          action: t(`budgets.actions.${action.label}`),
        })
      );
    }
  }
};

const handleCreate = () => {
  createVisible.value = true;
};

const resetForm = () => {
  formData.item_name = '';
  formData.item_code = '';
  formData.item_type = '';
  formData.plan_id = undefined;
  formData.budget_year = '';
  formData.planned_amount = '';
  formData.remark = '';
  formRef.value?.resetFields();
};

const submitCreate = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;
    if (!formData.plan_id) return;
    if (formData.planned_amount === '' || Number(formData.planned_amount) <= 0) return;
    submitLoading.value = true;
    try {
      await createBudgetItem({
        item_name: formData.item_name,
        item_code: formData.item_code || undefined,
        item_type: formData.item_type || undefined,
        plan_id: formData.plan_id,
        budget_year: formData.budget_year === '' ? undefined : Number(formData.budget_year),
        // 后端 CreateBudgetDto.planned_amount 为 rust_decimal（serde-floats 未启用，
        // JSON 浮点字面量反序列化即拒）：视图态字符串转两位小数十进制字符串下发
        planned_amount: Number(formData.planned_amount).toFixed(2),
        remark: formData.remark || undefined,
      });
      msg.success('legacyNotice142');
      createVisible.value = false;
      await loadList();
    } catch (error: unknown) {
      if (!isGlobalErrorShown(error)) {
        msg.error('legacyNotice141');
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

const handleDelete = async (row: BudgetItem) => {
  try {
    await ElMessageBox.confirm(
      t('budgets.confirm.deletePrompt', { itemName: row.item_name }),
      t('budgets.confirm.deleteTitle'),
      {
        confirmButtonText: t('budgets.confirm.deleteButton'),
        cancelButtonText: t('common.cancel'),
        type: 'warning',
      }
    );
    await deleteBudget(row.id);
    msg.deleteOk();
    await loadList();
  } catch (error) {
    if (isDialogDismissal(error)) return;
    if (!isGlobalErrorShown(error)) {
      msg.deleteFail();
    }
  }
};

const canDelete = (row: BudgetItem): boolean => row.status === 'draft';

/** 加载预算方案列表（创建明细时必选所属方案） */
const fetchPlanList = async () => {
  try {
    const res = await getBudgetPlanList({ page: 1, page_size: 200 });
    planList.value = Array.isArray(res.data) ? res.data : [];
  } catch (error) {
    logAuxLoadFailure(t('budgets.message.logPlanListFailed'), error);
  }
};

onMounted(() => {
  loadList();
  fetchPlanList();
});
</script>

<style scoped>
.budgets-page {
  padding: 20px;
}

.page-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16px;
}

.page-header h2 {
  margin: 0;
  font-size: 20px;
}

.header-actions {
  display: flex;
  gap: 12px;
  align-items: center;
}

.approval-records {
  padding: 8px 24px 8px 48px;
}

.approval-records-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
  font-weight: 600;
}

@media (max-width: 767px) {
  .budgets-page {
    padding: 12px;
  }
}
</style>
