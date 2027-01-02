<template>
  <div class="textile-safety-page">
    <el-card shadow="never">
      <div class="page-header">
        <h2>{{ t('textileSafety.index.pageTitle') }}</h2>
        <div class="header-actions">
          <el-select
            v-model="queryStatus"
            :placeholder="t('textileSafety.index.allStatus')"
            clearable
            style="width: 140px"
            @change="loadList"
          >
            <el-option
              v-for="(label, key) in SUBMISSION_STATUS_LABELS"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
          <el-select
            v-model="queryMarket"
            :placeholder="t('textileSafety.index.allMarket')"
            clearable
            style="width: 130px"
            @change="loadList"
          >
            <el-option
              v-for="(label, key) in TARGET_MARKET_LABELS"
              :key="key"
              :label="label"
              :value="key"
            />
          </el-select>
          <el-button
            v-permission="'textile-submissions:create'"
            type="primary"
            @click="openCreate"
            >{{ t('textileSafety.index.createButton') }}</el-button
          >
        </div>
      </div>

      <el-table v-loading="loading" :data="rows" border>
        <el-table-column
          prop="submission_no"
          :label="t('textileSafety.index.colSubmissionNo')"
          min-width="150"
        />
        <el-table-column :label="t('textileSafety.index.colSafetyCategory')" width="150">
          <template #default="{ row }">
            <el-tag size="small">{{
              SAFETY_CATEGORY_LABELS[row.safety_category] ?? row.safety_category
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="batch_no"
          :label="t('textileSafety.index.colBatch')"
          min-width="110"
          show-overflow-tooltip
        >
          <template #default="{ row }">{{
            row.batch_no || t('textileSafety.index.noBatch')
          }}</template>
        </el-table-column>
        <el-table-column prop="color_no" :label="t('textileSafety.index.colColorNo')" width="90" />
        <el-table-column :label="t('textileSafety.index.colGroupContact')" min-width="150">
          <template #default="{ row }">
            {{ END_USER_GROUP_LABELS[row.end_user_group] ?? row.end_user_group }} /
            {{ CONTACT_TYPE_LABELS[row.contact_type] ?? row.contact_type }}
          </template>
        </el-table-column>
        <el-table-column :label="t('textileSafety.index.colMarket')" width="90">
          <template #default="{ row }">{{
            TARGET_MARKET_LABELS[row.target_market] ?? row.target_market
          }}</template>
        </el-table-column>
        <el-table-column :label="t('textileSafety.index.colStatus')" width="100">
          <template #default="{ row }">
            <el-tag :type="statusTagType(row.status)">{{
              SUBMISSION_STATUS_LABELS[row.status] ?? t('textileSafety.index.unknownStatus')
            }}</el-tag>
          </template>
        </el-table-column>
        <el-table-column :label="t('textileSafety.index.colVerdict')" width="100">
          <template #default="{ row }">
            <el-tag v-if="row.overall_verdict" :type="verdictTagType(row.overall_verdict)">
              {{ VERDICT_LABELS[row.overall_verdict] ?? row.overall_verdict }}
            </el-tag>
            <span v-else class="muted">{{ t('textileSafety.index.notJudged') }}</span>
          </template>
        </el-table-column>
        <el-table-column :label="t('textileSafety.index.colActions')" width="220" fixed="right">
          <template #default="{ row }">
            <el-button link type="primary" @click="openDetail(row.id)">{{
              t('common.detail')
            }}</el-button>
            <el-button
              v-for="next in legalNext(row.status)"
              :key="next"
              v-permission="'textile-submissions:update'"
              link
              type="success"
              @click="advance(row, next)"
            >
              {{ actionLabel(row.status, next) }}
            </el-button>
          </template>
        </el-table-column>
      </el-table>

      <el-pagination
        v-if="!loading"
        v-model:current-page="page"
        v-model:page-size="pageSize"
        :total="total"
        layout="total, prev, pager, next, sizes"
        :page-sizes="[10, 20, 50]"
        style="margin-top: 12px; justify-content: flex-end"
        @current-change="loadList"
        @size-change="loadList"
      />
    </el-card>

    <el-dialog
      v-model="createVisible"
      :title="t('textileSafety.index.createButton')"
      :width="isPhone ? '95%' : '720px'"
      destroy-on-close
    >
      <el-form
        ref="createFormRef"
        :model="createForm"
        :rules="createRules"
        label-width="120px"
        :label-position="isPhone ? 'top' : 'right'"
      >
        <el-form-item :label="t('textileSafety.index.colSubmissionNo')" prop="submission_no">
          <el-input
            v-model="createForm.submission_no"
            :placeholder="t('textileSafety.index.submissionNoExample')"
          />
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colProductId')" prop="product_id">
          <el-input
            v-model="createForm.product_id"
            :placeholder="t('textileSafety.index.productIdPlaceholder')"
            @input="onProductIdInput"
          />
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colBatchNo')" prop="batch_no">
          <el-input
            v-model="createForm.batch_no"
            :placeholder="t('textileSafety.index.batchNoPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colColorNo')" prop="color_no">
          <el-input
            v-model="createForm.color_no"
            :placeholder="t('textileSafety.index.colorNoPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colProcessNo')" prop="process_no">
          <el-input v-model="createForm.process_no" />
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colEndUserGroup')" prop="end_user_group">
          <el-select v-model="createForm.end_user_group" style="width: 100%">
            <el-option
              v-for="o in optionList(END_USER_GROUP_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colContactType')" prop="contact_type">
          <el-select v-model="createForm.contact_type" style="width: 100%">
            <el-option
              v-for="o in optionList(CONTACT_TYPE_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colSafetyCategory')" prop="safety_category">
          <el-select v-model="createForm.safety_category" style="width: 100%">
            <el-option
              v-for="o in optionList(SAFETY_CATEGORY_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colProductForm')" prop="product_form">
          <el-select v-model="createForm.product_form" style="width: 100%">
            <el-option
              v-for="o in optionList(PRODUCT_FORM_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colTargetMarket')" prop="target_market">
          <el-select v-model="createForm.target_market" style="width: 100%">
            <el-option
              v-for="o in optionList(TARGET_MARKET_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colColorRole')" prop="color_role">
          <el-select v-model="createForm.color_role" style="width: 100%">
            <el-option
              v-for="o in optionList(COLOR_ROLE_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colExemptionTags')">
          <el-select
            v-model="createForm.exemption_tags"
            multiple
            style="width: 100%"
            :placeholder="t('textileSafety.index.exemptionPlaceholder')"
          >
            <el-option
              v-for="o in optionList(EXEMPTION_TAG_LABELS)"
              :key="o.value"
              :label="o.label"
              :value="o.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('textileSafety.index.colRemarks')">
          <el-input
            v-model="createForm.remarks"
            type="textarea"
            :rows="2"
            maxlength="500"
            show-word-limit
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="creating" @click="submitCreate">{{
          t('textileSafety.index.submitCreate')
        }}</el-button>
      </template>
    </el-dialog>

    <el-drawer
      v-model="detailVisible"
      :title="t('textileSafety.index.detailTitle')"
      size="72%"
      destroy-on-close
    >
      <SubmissionDetail v-if="detailId" :submission-id="detailId" @changed="onDetailChanged" />
    </el-drawer>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/request';
import { computed, onMounted, reactive, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import {
  createSubmission,
  listSubmissions,
  setSubmissionStatus,
  type CreateSubmissionBody,
  type TextileSubmission,
} from '@/api/textile-safety';
import {
  COLOR_ROLE_LABELS,
  CONTACT_TYPE_LABELS,
  END_USER_GROUP_LABELS,
  EXEMPTION_TAG_LABELS,
  PRODUCT_FORM_LABELS,
  SAFETY_CATEGORY_LABELS,
  STATUS_TRANSITIONS,
  SUBMISSION_STATUS_LABELS,
  TARGET_MARKET_LABELS,
  VERDICT_LABELS,
  optionList,
} from '@/constants/textile-safety';
import SubmissionDetail from './components/SubmissionDetail.vue';
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const { t } = useI18n({ useScope: 'global' });
const loading = ref(false);
const rows = ref<TextileSubmission[]>([]);
const total = ref(0);
const page = ref(1);
const pageSize = ref(20);
const queryStatus = ref('');
const queryMarket = ref('');

const createVisible = ref(false);
const creating = ref(false);
const createFormRef = ref<FormInstance>();
const createForm = reactive<CreateSubmissionBody & { color_role: string }>({
  submission_no: '',
  product_id: 0,
  batch_no: '',
  color_no: '',
  process_no: '',
  color_role: 'full',
  end_user_group: 'adult',
  contact_type: 'direct',
  safety_category: 'GB18401_B',
  product_form: 'final',
  target_market: 'dom',
  exemption_tags: [],
  remarks: '',
});

const createRules: FormRules = {
  submission_no: [
    {
      required: true,
      message: t('textileSafety.index.rules.submissionNoRequired'),
      trigger: 'blur',
    },
  ],
  product_id: [
    {
      validator: (_rule, value, callback) => {
        const n = Number(value);
        if (!Number.isInteger(n) || n <= 0) {
          callback(new Error(t('textileSafety.index.rules.productIdInvalid')));
        } else {
          callback();
        }
      },
      trigger: 'blur',
    },
  ],
  color_no: [
    { required: true, message: t('textileSafety.index.rules.colorNoRequired'), trigger: 'blur' },
  ],
  process_no: [
    { required: true, message: t('textileSafety.index.rules.processNoRequired'), trigger: 'blur' },
  ],
};

function onProductIdInput(v: string) {
  createForm.product_id = v === '' ? 0 : Number(v.replace(/[^\d]/g, ''));
}

const detailVisible = ref(false);
const detailId = ref<number | null>(null);

function openDetail(id: number) {
  detailId.value = id;
  detailVisible.value = true;
}

async function loadList() {
  loading.value = true;
  try {
    const data = await listSubmissions({
      status: queryStatus.value || undefined,
      target_market: queryMarket.value || undefined,
      page: page.value,
      page_size: pageSize.value,
    });
    rows.value = data.items;
    total.value = data.total;
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      msg.error('legacyNotice35');
    }
  } finally {
    loading.value = false;
  }
}

function openCreate() {
  createVisible.value = true;
}

async function submitCreate() {
  const valid = await createFormRef.value?.validate().catch(() => false);
  if (!valid) return;
  creating.value = true;
  try {
    await createSubmission({
      ...createForm,
      batch_no: createForm.batch_no?.trim() ? createForm.batch_no.trim() : null,
      remarks: createForm.remarks?.trim() ? createForm.remarks.trim() : null,
    });
    msg.success('legacyNotice133');
    createVisible.value = false;
    await loadList();
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(extractError(e, t('common.message.operationFailed')));
    }
  } finally {
    creating.value = false;
  }
}

function legalNext(status: string): string[] {
  return STATUS_TRANSITIONS[status] ?? [];
}

function actionLabel(from: string, to: string): string {
  if (to === 'withdrawn') return t('textileSafety.index.actionWithdraw');
  if (from === 'sampling' && to === 'sent') return t('textileSafety.index.actionConfirmSend');
  return t('textileSafety.index.actionAdvance', { status: SUBMISSION_STATUS_LABELS[to] ?? to });
}

async function advance(row: TextileSubmission, next: string) {
  try {
    await ElMessageBox.confirm(
      t('textileSafety.index.advanceConfirm', {
        no: row.submission_no,
        status: SUBMISSION_STATUS_LABELS[next] ?? next,
      }),
      t('textileSafety.index.advanceTitle'),
      { type: 'warning' }
    );
  } catch {
    return;
  }
  try {
    const result = await setSubmissionStatus(row.id, next);
    const link = result.stock_link;
    if (link.matched > 0 || link.updated_stock_ids.length > 0) {
      ElMessage.success(`${link.scope_note}${t('textileSafety.index.stockLinkedSuffix')}`);
    } else {
      ElMessage.warning(link.scope_note);
    }
    await loadList();
  } catch (e: unknown) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error(extractError(e, t('common.message.operationFailed')));
    }
  }
}

function onDetailChanged() {
  loadList();
}

function statusTagType(status: string) {
  if (status === 'judged') return 'warning';
  if (status === 'closed') return 'success';
  if (status === 'withdrawn') return 'info';
  if (status === 'reported' || status === 'sent') return 'primary';
  return 'info';
}

function verdictTagType(verdict: string) {
  if (verdict === 'pass') return 'success';
  if (verdict === 'fail') return 'danger';
  return 'info';
}

function extractError(e: unknown, fallback: string): string {
  const msg = (e as { response?: { data?: { message?: string } } })?.response?.data?.message;
  return msg || fallback;
}

onMounted(loadList);
</script>

<style scoped>
.page-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 12px;
}
.header-actions {
  display: flex;
  gap: 8px;
  align-items: center;
}
.muted {
  color: var(--el-text-color-secondary);
}
</style>
