<template>
  <div class="page">
    <el-card shadow="never">
      <template #header>
        <div class="card-header">
          <span>{{ t('badDebts.page.title') }}</span>
          <el-button type="primary" @click="openProvision">{{
            t('badDebts.page.runProvision')
          }}</el-button>
        </div>
      </template>
      <!-- 手机端：坏账单列卡片，动态列与桌面同源 -->
      <section v-if="isPhone" v-loading="loading" class="debt-mobile">
        <ul class="card-list">
          <li v-for="(row, index) in debts" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>ID</dt>
                <dd>{{ row.id }}</dd>
              </div>
              <div class="field">
                <dt>状态</dt>
                <dd>
                  <el-tag
                    :type="
                      row.status === 'confirmed'
                        ? 'success'
                        : row.status === 'reversed'
                          ? 'info'
                          : 'warning'
                    "
                  >
                    {{ BAD_DEBT_STATUS_LABEL[row.status] ?? t('badDebts.labels.unknownStatus') }}
                  </el-tag>
                </dd>
              </div>
              <div v-for="col in debtExtraCols" :key="col.prop" class="field">
                <dt>{{ col.label }}</dt>
                <dd>{{ row[col.prop] }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button v-if="row.status === 'pending'" type="primary" @click="onConfirm(row)">
                确认
              </el-button>
              <el-button v-if="row.status === 'confirmed'" type="warning" @click="onReverse(row)">
                冲销
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table v-if="!isPhone" v-loading="loading" :data="debts" border>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column :label="t('badDebts.columns.status')" width="110">
          <template #default="{ row }">
            <el-tag
              :type="
                row.status === 'confirmed'
                  ? 'success'
                  : row.status === 'reversed'
                    ? 'info'
                    : 'warning'
              "
            >
              {{ BAD_DEBT_STATUS_LABEL[row.status] ?? t('badDebts.labels.unknownStatus') }}
            </el-tag>
          </template>
        </el-table-column>
        <template v-for="col in debtExtraCols" :key="col.prop">
          <el-table-column
            :prop="col.prop"
            :label="col.label"
            min-width="140"
            show-overflow-tooltip
          />
        </template>
        <el-table-column :label="t('badDebts.columns.operation')" width="180" fixed="right">
          <template #default="{ row }">
            <el-button
              v-if="row.status === 'pending'"
              size="small"
              type="primary"
              @click="onConfirm(row)"
              >确认</el-button
            >
            <el-button
              v-if="row.status === 'confirmed'"
              size="small"
              type="warning"
              @click="onReverse(row)"
              >冲销</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-card shadow="never" class="mt">
      <template #header><span>催收任务</span></template>
      <!-- 手机端：催收任务单列卡片，动态列与桌面同源 -->
      <section v-if="isPhone" v-loading="loadingTasks" class="task-mobile">
        <ul class="card-list">
          <li v-for="(row, index) in tasks" :key="row.id ?? index" class="card-item">
            <dl class="card-fields">
              <div class="field field-emphasis">
                <dt>ID</dt>
                <dd>{{ row.id }}</dd>
              </div>
              <div class="field">
                <dt>状态</dt>
                <dd>
                  <el-tag
                    :type="
                      row.status === 'cancelled'
                        ? 'info'
                        : row.status === 'completed'
                          ? 'success'
                          : 'primary'
                    "
                  >
                    {{
                      COLLECTION_TASK_STATUS_LABEL[row.status] ?? t('badDebts.labels.unknownStatus')
                    }}
                  </el-tag>
                </dd>
              </div>
              <div v-for="col in taskExtraCols" :key="col.prop" class="field">
                <dt>{{ col.label }}</dt>
                <dd>{{ row[col.prop] }}</dd>
              </div>
            </dl>
            <div class="card-actions">
              <el-button
                v-if="row.status !== 'cancelled' && row.status !== 'completed'"
                @click="onReassign(row)"
              >
                转派
              </el-button>
              <el-button
                v-if="row.status !== 'cancelled'"
                type="danger"
                plain
                @click="onCancelTask(row)"
              >
                取消
              </el-button>
            </div>
          </li>
        </ul>
      </section>

      <el-table v-if="!isPhone" v-loading="loadingTasks" :data="tasks" border>
        <el-table-column prop="id" label="ID" width="70" />
        <el-table-column :label="t('badDebts.columns.status')" width="110">
          <template #default="{ row }">
            <el-tag
              :type="
                row.status === 'cancelled'
                  ? 'info'
                  : row.status === 'completed'
                    ? 'success'
                    : 'primary'
              "
            >
              {{ COLLECTION_TASK_STATUS_LABEL[row.status] ?? t('badDebts.labels.unknownStatus') }}
            </el-tag>
          </template>
        </el-table-column>
        <template v-for="col in taskExtraCols" :key="col.prop">
          <el-table-column
            :prop="col.prop"
            :label="col.label"
            min-width="140"
            show-overflow-tooltip
          />
        </template>
        <el-table-column :label="t('badDebts.columns.operation')" width="180" fixed="right">
          <template #default="{ row }">
            <el-button
              v-if="row.status !== 'cancelled' && row.status !== 'completed'"
              size="small"
              @click="onReassign(row)"
              >转派</el-button
            >
            <el-button
              v-if="row.status !== 'cancelled'"
              size="small"
              type="danger"
              plain
              @click="onCancelTask(row)"
              >取消</el-button
            >
          </template>
        </el-table-column>
      </el-table>
    </el-card>

    <el-dialog
      v-model="provisionVisible"
      :title="t('badDebts.provision.dialogTitle')"
      :width="isPhone ? '95%' : '460px'"
    >
      <el-form
        ref="provisionFormRef"
        :model="provisionForm"
        :rules="provisionRules"
        label-width="120px"
      >
        <el-form-item :label="t('badDebts.provision.periodYear')" prop="period_year">
          <el-input v-model="provisionForm.period_year" class="w-full" inputmode="numeric" />
        </el-form-item>
        <el-form-item :label="t('badDebts.provision.periodMonth')" prop="period_month">
          <el-input v-model="provisionForm.period_month" class="w-full" inputmode="numeric" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="provisionVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="onProvision">执行</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue';
import { msg } from '@/utils/message';
import { useI18n } from 'vue-i18n';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { logAuxLoadFailure } from '@/utils/logger';
import { numberInputRules } from '@/utils/number-input';
import {
  cancelCollectionTask,
  confirmBadDebt,
  getBadDebtList,
  getCollectionTaskList,
  reassignCollectionTask,
  reverseBadDebt,
  runProvision,
  BAD_DEBT_STATUS_LABEL,
  COLLECTION_TASK_STATUS_LABEL,
  type BadDebt,
  type CollectionTask,
} from '@/api/bad-debt';

const { t } = useI18n({ useScope: 'global' });
const debts = ref<BadDebt[]>([]);
const tasks = ref<CollectionTask[]>([]);
const loading = ref(false);
const loadingTasks = ref(false);
const saving = ref(false);
const provisionVisible = ref(false);
const provisionForm = reactive({
  period_year: String(new Date().getFullYear()),
  period_month: String(new Date().getMonth() + 1),
});
const provisionFormRef = ref<FormInstance>();
const provisionRules: FormRules = {
  period_year: numberInputRules({
    label: t('badDebts.provision.periodYear'),
    required: true,
    min: 2000,
    max: 2100,
    integer: true,
  }),
  period_month: numberInputRules({
    label: t('badDebts.provision.periodMonth'),
    required: true,
    min: 1,
    max: 12,
    integer: true,
  }),
};

function openProvision() {
  provisionForm.period_year = String(new Date().getFullYear());
  provisionForm.period_month = String(new Date().getMonth() + 1);
  provisionFormRef.value?.clearValidate();
  provisionVisible.value = true;
}

const unwrapList = <T,>(p: unknown): T[] => (p as { data: { items: T[] } }).data.items;

const debtExtraCols = computed(() => extraCols(debts.value));
const taskExtraCols = computed(() => extraCols(tasks.value));

function extraCols(rows: Array<Record<string, unknown>>) {
  const skip = new Set(['id', 'status', 'created_at', 'updated_at']);
  const cols: Array<{ prop: string; label: string }> = [];
  const sample = rows[0] ?? {};
  for (const key of Object.keys(sample)) {
    if (skip.has(key) || cols.length >= 5) continue;
    if (typeof sample[key] === 'object' && sample[key] !== null) continue;
    cols.push({ prop: key, label: key.replace(/_/g, ' ') });
  }
  return cols;
}

async function load() {
  loading.value = true;
  loadingTasks.value = true;
  try {
    const [d, t] = await Promise.all([getBadDebtList(), getCollectionTaskList()]);
    debts.value = unwrapList<BadDebt>(d);
    tasks.value = unwrapList<CollectionTask>(t);
  } catch (e: unknown) {
    logAuxLoadFailure(t('badDebts.loadFailed'), e);
  } finally {
    loading.value = false;
    loadingTasks.value = false;
  }
}

async function onProvision() {
  const valid = await provisionFormRef.value?.validate().catch(() => false);
  if (!valid) return;
  saving.value = true;
  try {
    await runProvision({
      period_year: Number(provisionForm.period_year),
      period_month: Number(provisionForm.period_month),
    });
    msg.success('legacyNotice88');
    provisionVisible.value = false;
    await load();
  } finally {
    saving.value = false;
  }
}

async function onConfirm(row: BadDebt) {
  await ElMessageBox.confirm(t('badDebts.provision.confirm'), t('common.confirm'));
  await confirmBadDebt(row.id);
  msg.success('legacyNotice62');
  await load();
}

async function onReverse(row: BadDebt) {
  await ElMessageBox.confirm(
    t('badDebts.provision.writeOffConfirm'),
    t('badDebts.provision.writeOffTitle')
  );
  await reverseBadDebt(row.id);
  msg.success('legacyNotice53');
  await load();
}

const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

async function onReassign(row: CollectionTask) {
  // 不加 inputPattern 时留空会以 Number('') === 0 提交，把催收任务派给不存在的用户 ID=0，
  // 后端按 i32 正常收下 ⇒ 派单"看起来成功了"，任务却落进无人处理的账户。
  const { value } = await ElMessageBox.prompt(
    t('badDebts.reassign.prompt'),
    t('badDebts.reassign.title'),
    {
      inputPattern: /^\d+$/,
      inputErrorMessage: t('badDebts.reassign.userIdInvalid'),
    }
  );
  await reassignCollectionTask(row.id, { assigned_to: Number(value) });
  ElMessage.success(t('badDebts.reassign.success'));
  await load();
}

async function onCancelTask(row: CollectionTask) {
  // 后端 CancelTaskRequest.cancel_reason 必填且服务层校验 trim 非空
  // （api/bad-debt.ts::CancelCollectionTaskInput），确认框升级为输入框采集原因；
  // 复用发票/核销/合同取消共用的 actionForm.cancelReason* 既有键，不新增 locale 键。
  const { value } = await ElMessageBox.prompt(
    t('actionForm.cancelReasonTip'),
    t('actionForm.cancelReasonTitle'),
    {
      inputValidator: (v: string) => v.trim().length > 0 || t('actionForm.cancelReasonRequired'),
      inputPlaceholder: t('actionForm.cancelReasonPlaceholder'),
    }
  );
  await cancelCollectionTask(row.id, { cancel_reason: value.trim() });
  msg.success('legacyNotice56');
  await load();
}

onMounted(load);
</script>

<style scoped>
.card-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}
.mt {
  margin-top: 16px;
}

.debt-mobile .card-list,
.task-mobile .card-list {
  list-style: none;
  margin: 0;
  padding: 0;
}

.debt-mobile .card-item,
.task-mobile .card-item {
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 12px;
  margin-bottom: 12px;
}

.debt-mobile .card-fields > div,
.task-mobile .card-fields > div {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  padding: 4px 0;
}

.debt-mobile .card-fields dt,
.task-mobile .card-fields dt {
  color: var(--bx-text-secondary);
  flex-shrink: 0;
}

.debt-mobile .card-fields dd,
.task-mobile .card-fields dd {
  margin: 0;
  text-align: right;
  word-break: break-all;
}

.debt-mobile .field-emphasis dd,
.task-mobile .field-emphasis dd {
  font-weight: 500;
}

.debt-mobile .card-actions,
.task-mobile .card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--bx-border-lighter);
}

.debt-mobile .card-actions .el-button,
.task-mobile .card-actions .el-button {
  margin: 0;
}
</style>
