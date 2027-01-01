<!--
  TransferTab.vue - 转账记录 Tab
  来源：原 fund/index.vue 中 转账记录 tab 内容
  拆分日期：2026-06-15 B3-2
-->
<template>
  <div class="transfer-tab">
    <el-card class="table-card">
      <template #header>
        <div class="card-header">
          <span>{{ t('fund.transferTab.sectionTitle') }}</span>
          <el-button type="success" @click="openTransferDialog()">
            <el-icon><Money /></el-icon>{{ t('fund.transferTab.buttonNewTransfer') }}
          </el-button>
        </div>
      </template>

      <!-- 手机端：转账记录单列卡片 -->
      <section v-if="isPhone" v-loading="transferLoading" class="fund-transfer-mobile">
        <ul class="card-list" :aria-label="t('fund.transferTab.tableAriaLabel')">
          <li v-for="(row, index) in transferList" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>{{ t('fund.transferTab.columnTransferNo') }}</dt>
                <dd>{{ row.transfer_no }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnFromAccount') }}</dt>
                <dd>{{ row.from_account_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnToAccount') }}</dt>
                <dd>{{ row.to_account_name }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnAmount') }}</dt>
                <dd>
                  <span class="balance-positive">¥{{ Number(row.amount ?? 0).toFixed(2) }}</span>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnStatus') }}</dt>
                <dd>
                  <el-tag :type="getTransferStatusType(row.status)">
                    {{ getTransferStatusLabel(row.status) }}
                  </el-tag>
                </dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnRemark') }}</dt>
                <dd>{{ row.remark }}</dd>
              </div>
              <div class="field">
                <dt>{{ t('fund.transferTab.columnCreatedAt') }}</dt>
                <dd>{{ formatDateTime(row.created_at) }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button type="primary" plain @click="viewTransferDetail(row)">
                {{ t('fund.transferTab.buttonDetail') }}
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table
        v-if="!isPhone"
        v-loading="transferLoading"
        :data="transferList"
        stripe
        border
        :aria-label="t('fund.transferTab.tableAriaLabel')"
      >
        <el-table-column
          prop="transfer_no"
          :label="t('fund.transferTab.columnTransferNo')"
          width="180"
        />
        <el-table-column
          prop="from_account_name"
          :label="t('fund.transferTab.columnFromAccount')"
          min-width="140"
        />
        <el-table-column
          prop="to_account_name"
          :label="t('fund.transferTab.columnToAccount')"
          min-width="140"
        />
        <el-table-column prop="amount" :label="t('fund.transferTab.columnAmount')" width="140">
          <template #default="{ row }">
            <span class="balance-positive">¥{{ Number(row.amount ?? 0).toFixed(2) }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="status" :label="t('fund.transferTab.columnStatus')" width="100">
          <template #default="{ row }">
            <el-tag :type="getTransferStatusType(row.status)">
              {{ getTransferStatusLabel(row.status) }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="remark"
          :label="t('fund.transferTab.columnRemark')"
          min-width="150"
          show-overflow-tooltip
        />
        <el-table-column
          prop="created_at"
          :label="t('fund.transferTab.columnCreatedAt')"
          width="160"
        />
        <el-table-column :label="t('fund.transferTab.columnActions')" width="100" fixed="right">
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="viewTransferDetail(row)">{{
              t('fund.transferTab.buttonDetail')
            }}</el-button>
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-container">
        <el-pagination
          v-if="!transferLoading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="transferTotal"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="t('fund.transferTab.paginationAriaLabel')"
        />
      </div>
    </el-card>

    <el-dialog
      v-model="transferVisible"
      class="document-large-dialog"
      :title="t('fund.transferTab.dialogTitle')"
      :width="isPhone ? '95%' : '1280px'"
      :aria-label="t('fund.transferTab.dialogAriaLabel')"
    >
      <el-form
        ref="transferFormRef"
        :model="transferForm"
        :rules="transferRules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="t('fund.transferTab.formAriaLabel')"
      >
        <el-form-item :label="t('fund.transferTab.fieldFromAccount')" prop="from_account_id">
          <el-select
            v-model="transferForm.from_account_id"
            :placeholder="t('fund.transferTab.placeholderFromAccount')"
            style="width: 100%"
            filterable
            @change="handleFromAccountChange"
          >
            <el-option
              v-for="account in activeAccounts"
              :key="account.id"
              :label="formatFromAccountLabel(account)"
              :value="account.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('fund.transferTab.fieldToAccount')" prop="to_account_id">
          <el-select
            v-model="transferForm.to_account_id"
            :placeholder="t('fund.transferTab.placeholderToAccount')"
            style="width: 100%"
            filterable
          >
            <el-option
              v-for="account in otherAccounts"
              :key="account.id"
              :label="formatToAccountLabel(account)"
              :value="account.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('fund.transferTab.fieldAmount')" prop="amount">
          <el-input
            v-model="transferForm.amount"
            inputmode="decimal"
            style="width: 100%"
            :placeholder="t('fund.transferTab.placeholderAmount')"
          />
          <div v-if="selectedFromAccount" class="balance-hint">
            {{ t('fund.transferTab.availableBalance') }}:
            <span class="balance-available"
              >¥{{
                Number(
                  selectedFromAccount.available_balance ?? selectedFromAccount.balance ?? 0
                ).toFixed(2)
              }}</span
            >
          </div>
        </el-form-item>
        <el-form-item :label="t('fund.transferTab.fieldRemark')">
          <el-input
            v-model="transferForm.remark"
            type="textarea"
            :rows="3"
            :placeholder="t('fund.transferTab.placeholderRemark')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="transferVisible = false">{{
          t('fund.transferTab.buttonCancel')
        }}</el-button>
        <el-button type="primary" :loading="transferSubmitLoading" @click="handleTransferSubmit">{{
          t('fund.transferTab.buttonConfirmTransfer')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { ref, reactive, computed, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { Money } from '@element-plus/icons-vue';
import {
  getFundAccountList,
  getFundTransfer,
  transferFund,
  type FundAccount,
  type FundTransferRecord,
} from '@/api/fund';
import { LARGE_TRANSFER_THRESHOLD } from '@/constants/large-transfer';
import { isDialogDismissal } from '@/utils/monitor';
import { formatDateTime } from '@/utils';
// ：接入 useTableApi，消除手写 transferList/transferLoading/transferTotal/fetchTransfers 重复
import { useTableApi } from '@/composables/useTableApi';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const transferSubmitLoading = ref(false);
const transferVisible = ref(false);
const accountList = ref<FundAccount[]>([]);
const transferFormRef = ref<FormInstance>();

// ：useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
// getFundTransferList 返回 ApiResponse<FundTransferRecord[]>（{ data: T[] }），useTableApi detectList 会 fallback 到 obj.data
const {
  data: transferList,
  loading: transferLoading,
  page,
  pageSize,
  total: transferTotal,
  refresh: fetchTransfers,
} = useTableApi<FundTransferRecord>({
  url: '/fund-management/transfers',
  onError: (err: unknown) => {
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(
        (err instanceof Error ? err.message : String(err)) ||
          t('fund.transferTab.messageFetchFailed')
      );
    }
  },
});

const transferForm = reactive({
  from_account_id: undefined as number | undefined,
  to_account_id: undefined as number | undefined,
  amount: '',
  remark: '',
});

const transferRules: FormRules = {
  from_account_id: [
    { required: true, message: t('fund.transferTab.validateFromAccount'), trigger: 'change' },
  ],
  to_account_id: [
    { required: true, message: t('fund.transferTab.validateToAccount'), trigger: 'change' },
  ],
  amount: [
    { required: true, message: t('fund.transferTab.validateAmount'), trigger: 'blur' },
    {
      validator: (_rule, value, callback) => {
        const num = Number(value);
        const fractionDigits = (String(value ?? '').split('.')[1] || '').length;
        if (value === '' || !Number.isFinite(num) || num < 0.01 || fractionDigits > 2) {
          callback(new Error(t('fund.transferTab.validateAmountPositive')));
        } else if (num > availableBalance.value) {
          callback(new Error(t('fund.transferTab.validateAmountExceed')));
        } else {
          callback();
        }
      },
      trigger: 'blur',
    },
  ],
};

const activeAccounts = computed(() => {
  return accountList.value.filter(acc => acc.status === 'active');
});

const otherAccounts = computed(() => {
  return activeAccounts.value.filter(acc => acc.id !== transferForm.from_account_id);
});

const selectedFromAccount = computed(() => {
  return accountList.value.find(acc => acc.id === transferForm.from_account_id);
});

const availableBalance = computed(() => {
  if (!selectedFromAccount.value) return 999999999;
  const raw = selectedFromAccount.value.available_balance ?? selectedFromAccount.value.balance;
  if (raw === null || raw === undefined || raw === '') {
    throw new Error('可用余额列缺失：后端未返回该字段');
  }
  const n = Number(raw);
  if (!Number.isFinite(n)) {
    throw new Error(`可用余额列无法归一为数字：${JSON.stringify(raw)}`);
  }
  return n;
});

/** 格式化转出账户下拉选项标签 */
const formatFromAccountLabel = (account: FundAccount): string => {
  const balance = Number(account.available_balance ?? account.balance ?? 0).toFixed(2);
  return `${account.account_name} (${t('fund.transferTab.available')}: ¥${balance})`;
};

/** 格式化转入账户下拉选项标签 */
const formatToAccountLabel = (account: FundAccount): string => {
  const balance = Number(account.balance ?? 0).toFixed(2);
  return `${account.account_name} (${t('fund.transferTab.current')}: ¥${balance})`;
};

const fetchAccounts = async () => {
  try {
    const res = await getFundAccountList();
    // 后端 list_accounts 返回 ApiResponse<Vec<Model>> ⇒ data 就是裸数组
    accountList.value = res.data;
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      const err = e as Error;
      ElMessage.error(err.message || t('fund.transferTab.messageFetchAccountsFailed'));
    }
  }
};

const openTransferDialog = () => {
  transferForm.from_account_id = undefined;
  transferForm.to_account_id = undefined;
  transferForm.amount = '';
  transferForm.remark = '';
  transferVisible.value = true;
};

const handleFromAccountChange = () => {
  if (transferForm.from_account_id === transferForm.to_account_id) {
    transferForm.to_account_id = undefined;
  }
};

const handleTransferSubmit = async () => {
  if (!transferFormRef.value) return;
  await transferFormRef.value.validate(async valid => {
    if (!valid) return;
    // 大额调拨先走显式二次确认；取消或关闭弹窗属用户放弃，不是错误，静默返回
    const amountNum = Number(transferForm.amount);
    const isLarge = amountNum > LARGE_TRANSFER_THRESHOLD;
    if (isLarge) {
      try {
        await ElMessageBox.confirm(
          t('fund.transferTab.largeConfirmMessage', {
            amount: amountNum.toFixed(2),
            threshold: LARGE_TRANSFER_THRESHOLD.toFixed(2),
          }),
          t('fund.transferTab.largeConfirmTitle'),
          {
            type: 'warning',
            confirmButtonText: t('fund.transferTab.buttonConfirmTransfer'),
            cancelButtonText: t('fund.transferTab.buttonCancel'),
          }
        );
      } catch (reason: unknown) {
        if (!isDialogDismissal(reason) && !isGlobalErrorShown(reason)) {
          ElMessage.error(
            reason instanceof Error
              ? reason.message
              : String(reason) || t('fund.transferTab.messageTransferFailed')
          );
        }
        return;
      }
    }
    transferSubmitLoading.value = true;
    try {
      await transferFund({
        from_account_id: transferForm.from_account_id!,
        to_account_id: transferForm.to_account_id!,
        amount: amountNum,
        reason: transferForm.remark || undefined,
        ...(isLarge ? { confirm_large: true } : {}),
      });
      ElMessage.success(t('fund.transferTab.messageTransferSuccess'));
      transferVisible.value = false;
      fetchTransfers();
    } catch (e) {
      if (!isGlobalErrorShown(e)) {
        const err = e as Error;
        ElMessage.error(err.message || t('fund.transferTab.messageTransferFailed'));
      }
    } finally {
      transferSubmitLoading.value = false;
    }
  });
};

/** 构造转账详情多行文本（拆分以控制 viewTransferDetail 行数） */
const buildTransferDetailLines = (d: FundTransferRecord): string[] => {
  return [
    t('fund.transferTab.detailTransferNo', { value: d.transfer_no }),
    t('fund.transferTab.detailFromAccount', { value: d.from_account_name || '-' }),
    t('fund.transferTab.detailToAccount', { value: d.to_account_name || '-' }),
    t('fund.transferTab.detailAmount', { value: Number(d.amount ?? 0).toFixed(2) }),
    t('fund.transferTab.detailCurrentStatus', { value: getTransferStatusLabel(d.status) }),
    t('fund.transferTab.detailCreatedAt', { value: d.created_at }),
    t('fund.transferTab.detailRemark', { value: d.remark || '-' }),
  ];
};

// a P1-1 修复：接入 getFundTransfer API 展示转账详情
const viewTransferDetail = async (row: FundTransferRecord) => {
  try {
    const res = await getFundTransfer(row.id);
    const d = res.data;
    if (!d) {
      ElMessage.warning(t('fund.transferTab.messageDetailNotFound'));
      return;
    }
    const lines = buildTransferDetailLines(d);
    await ElMessageBox.alert(lines.join('\n'), t('fund.transferTab.detailTitle'), {
      confirmButtonText: t('fund.transferTab.buttonClose'),
    });
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      const err = e as Error;
      ElMessage.error(err.message || t('fund.transferTab.messageFetchDetailFailed'));
    }
  }
};

const getTransferStatusType = (status: string | null | undefined) => {
  const map: Record<string, string> = {
    success: 'success',
    pending: 'warning',
    failed: 'danger',
    processing: 'info',
  };
  return map[status ?? ''] || 'info';
};

/** 转账状态 → i18n 标签（语言切换响应） */
const getTransferStatusLabel = (status: string | null | undefined): string => {
  switch (status) {
    case 'success':
      return t('fund.transferTab.statusSuccess');
    case 'pending':
      return t('fund.transferTab.statusPending');
    case 'failed':
      return t('fund.transferTab.statusFailed');
    case 'processing':
      return t('fund.transferTab.statusProcessing');
    default:
      return status ?? '-';
  }
};

onMounted(() => {
  fetchAccounts();
});
</script>

<style scoped>
.fund-account-mobile .card-list,
.fund-transfer-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.fund-account-mobile .card-item,
.fund-transfer-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.fund-account-mobile .card-fields > div,
.fund-transfer-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.fund-account-mobile .card-fields dt,
.fund-transfer-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.fund-account-mobile .card-fields dd,
.fund-transfer-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.fund-account-mobile .field-emphasis dd,
.fund-transfer-mobile .field-emphasis dd {
  font-weight: 500;
}

.fund-account-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.fund-account-mobile .card-actions .el-button {
  margin: 0;
}
</style>
