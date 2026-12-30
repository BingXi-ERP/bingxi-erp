<template>
  <div class="subscription-panel" :class="{ 'subscription-panel--phone': isPhone }">
    <el-tabs v-model="innerTab">
      <el-tab-pane :label="t('advancedModule.tabSubscription')" name="subscriptions">
        <div class="toolbar">
          <el-button type="primary" @click="openCreate">{{
            t('advancedModule.subscription.create')
          }}</el-button>
          <el-button plain @click="loadSubscriptions">{{ t('common.refresh') }}</el-button>
        </div>
        <section
          v-if="isPhone"
          v-loading="subLoading"
          class="subscription-mobile subscriptions-mobile"
        >
          <ul class="card-list" :aria-label="t('advancedModule.ariaSubscriptionList')">
            <li v-for="row in subscriptions" :key="row.id" class="card-item">
              <dl class="card-fields">
                <div>
                  <dt>ID</dt>
                  <dd>{{ row.id }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.name') }}</dt>
                  <dd>{{ row.name }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.templateId') }}</dt>
                  <dd>{{ templateName(row.template_id) }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.frequency') }}</dt>
                  <dd>
                    <el-tag>{{ scheduleLabel(row.frequency) }}</el-tag>
                  </dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.recipients') }}</dt>
                  <dd>{{ row.recipients.join('；') || '-' }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.exportFormat') }}</dt>
                  <dd>{{ row.export_format }}</dd>
                </div>
                <div>
                  <dt>{{ t('common.status') }}</dt>
                  <dd>
                    <el-tag :type="row.is_enabled ? 'success' : 'info'">
                      {{
                        row.is_enabled
                          ? t('common.enable')
                          : t('advancedModule.subscription.inactive')
                      }}
                    </el-tag>
                  </dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.lastRunAt') }}</dt>
                  <dd>{{ row.last_run_at || '-' }}</dd>
                </div>
              </dl>
              <div class="card-actions">
                <el-button link type="primary" @click="openEdit(row)">{{
                  t('common.edit')
                }}</el-button>
                <el-button link @click="handleToggle(row)">{{
                  row.is_enabled ? t('advancedModule.subscription.inactive') : t('common.enable')
                }}</el-button>
                <el-button link type="success" @click="handleSendNow(row)">{{
                  t('advancedModule.subscription.sendNow')
                }}</el-button>
                <el-button link type="danger" @click="handleDelete(row)">{{
                  t('common.delete')
                }}</el-button>
              </div>
            </li>
          </ul>
          <el-empty
            v-if="!subLoading && subscriptions.length === 0"
            :description="t('components.v2Table.empty')"
          />
        </section>
        <el-table v-if="!isPhone" v-else v-loading="subLoading" :data="subscriptions" border>
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column
            prop="name"
            :label="t('advancedModule.subscription.name')"
            min-width="140"
            show-overflow-tooltip
          />
          <el-table-column :label="t('advancedModule.subscription.templateId')" width="160">
            <template #default="{ row }">{{ templateName(row.template_id) }}</template>
          </el-table-column>
          <el-table-column
            prop="frequency"
            :label="t('advancedModule.subscription.frequency')"
            width="90"
          >
            <template #default="{ row }">
              <el-tag>{{ scheduleLabel(row.frequency) }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column
            :label="t('advancedModule.subscription.recipients')"
            min-width="180"
            show-overflow-tooltip
          >
            <template #default="{ row }">{{ row.recipients.join('；') || '-' }}</template>
          </el-table-column>
          <el-table-column
            prop="export_format"
            :label="t('advancedModule.subscription.exportFormat')"
            width="90"
          />
          <el-table-column :label="t('common.status')" width="90">
            <template #default="{ row }">
              <el-tag :type="row.is_enabled ? 'success' : 'info'">
                {{
                  row.is_enabled ? t('common.enable') : t('advancedModule.subscription.inactive')
                }}
              </el-tag>
            </template>
          </el-table-column>
          <el-table-column
            prop="last_run_at"
            :label="t('advancedModule.subscription.lastRunAt')"
            width="160"
          >
            <template #default="{ row }">{{ row.last_run_at || '-' }}</template>
          </el-table-column>
          <el-table-column :label="t('common.action')" width="250" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" size="small" @click="openEdit(row)">{{
                t('common.edit')
              }}</el-button>
              <el-button link size="small" @click="handleToggle(row)">{{
                row.is_enabled ? t('advancedModule.subscription.inactive') : t('common.enable')
              }}</el-button>
              <el-button link type="success" size="small" @click="handleSendNow(row)">{{
                t('advancedModule.subscription.sendNow')
              }}</el-button>
              <el-button link type="danger" size="small" @click="handleDelete(row)">{{
                t('common.delete')
              }}</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>

      <el-tab-pane :label="t('advancedModule.tabFieldsPreview')" name="preview">
        <div class="section-block">
          <h4>{{ t('advancedModule.subscription.fieldsQueryTitle') }}</h4>
          <div class="toolbar">
            <el-select
              v-model="fieldType"
              style="width: 180px"
              :placeholder="t('advancedModule.subscription.templateType')"
            >
              <el-option label="sales" value="sales" />
              <el-option label="inventory" value="inventory" />
              <el-option label="production" value="production" />
              <el-option label="finance" value="finance" />
              <el-option label="customer" value="customer" />
            </el-select>
            <el-button type="primary" plain :loading="fieldLoading" @click="loadFields">{{
              t('advancedModule.subscription.loadFields')
            }}</el-button>
          </div>
          <template v-if="fields.length">
            <section v-if="isPhone" class="subscription-mobile fields-mobile">
              <ul class="card-list" :aria-label="t('advancedModule.subscription.fieldsListAria')">
                <li v-for="(row, index) in fields" :key="row.key + '-' + index" class="card-item">
                  <dl class="card-fields">
                    <div>
                      <dt>{{ t('advancedModule.subscription.fieldKey') }}</dt>
                      <dd>{{ row.key }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('advancedModule.subscription.fieldName') }}</dt>
                      <dd>{{ row.label }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('advancedModule.subscription.fieldType') }}</dt>
                      <dd>{{ row.type }}</dd>
                    </div>
                    <div>
                      <dt>{{ t('advancedModule.subscription.sortable') }}</dt>
                      <dd>{{ row.sortable ? t('common.yes') : t('common.no') }}</dd>
                    </div>
                  </dl>
                </li>
              </ul>
            </section>
            <el-table v-if="!isPhone" v-else :data="fields" border size="small">
              <el-table-column
                prop="key"
                :label="t('advancedModule.subscription.fieldKey')"
                min-width="140"
              />
              <el-table-column
                prop="label"
                :label="t('advancedModule.subscription.fieldName')"
                min-width="140"
              />
              <el-table-column
                prop="type"
                :label="t('advancedModule.subscription.fieldType')"
                width="100"
              />
              <el-table-column :label="t('advancedModule.subscription.sortable')" width="90">
                <template #default="{ row }">{{
                  row.sortable ? t('common.yes') : t('common.no')
                }}</template>
              </el-table-column>
            </el-table>
          </template>
        </div>

        <div class="section-block">
          <h4>{{ t('advancedModule.subscription.enhancedPreview') }}</h4>
          <div class="toolbar">
            <el-input
              v-model="previewTemplateId"
              :placeholder="t('advancedModule.subscription.templateIdPlaceholder')"
              style="width: 140px"
            />
            <el-button type="primary" plain :loading="previewLoading" @click="loadPreview">{{
              t('advancedModule.subscription.preview')
            }}</el-button>
          </div>
          <template v-if="previewResult">
            <section v-if="isPhone" class="subscription-mobile preview-mobile">
              <ul class="card-list" :aria-label="t('advancedModule.subscription.enhancedPreview')">
                <li v-for="(row, rowIndex) in previewRows" :key="rowIndex" class="card-item">
                  <dl class="card-fields">
                    <div v-for="(col, colIndex) in previewColumns" :key="col">
                      <dt>{{ col }}</dt>
                      <dd>{{ row[colIndex] }}</dd>
                    </div>
                  </dl>
                </li>
              </ul>
              <el-empty
                v-if="previewRows.length === 0"
                :description="t('components.v2Table.empty')"
              />
            </section>
            <el-table
              v-if="!isPhone"
              v-else
              :data="previewRows"
              border
              size="small"
              max-height="360"
            >
              <!-- data 每行是按列序的字符串数组，非以列名为键的对象，故按位置索引渲染 -->
              <el-table-column
                v-for="(col, idx) in previewColumns"
                :key="col"
                :label="col"
                min-width="120"
                show-overflow-tooltip
              >
                <template #default="{ row }">{{ row[idx] }}</template>
              </el-table-column>
            </el-table>
            <p class="preview-total">
              {{ t('advancedModule.subscription.previewTotal', { count: previewResult.total }) }}
            </p>
          </template>
        </div>
      </el-tab-pane>
    </el-tabs>

    <el-dialog
      v-model="subDialogVisible"
      :title="subDialogTitle"
      :width="isPhone ? 'calc(100vw - 24px)' : '520'"
    >
      <el-form :model="subForm" label-width="100px" :label-position="isPhone ? 'top' : 'right'">
        <el-form-item :label="t('advancedModule.subscription.name')" required>
          <el-input
            v-model="subForm.name"
            :placeholder="t('advancedModule.subscription.name')"
            maxlength="100"
          />
        </el-form-item>
        <el-form-item :label="t('advancedModule.subscription.templateId')" required>
          <!-- 后端 UpdateSubscriptionRequest 无 template_id：编辑态模板不可改残 -->
          <el-select v-model="subForm.template_id" :disabled="!!editingId" style="width: 100%">
            <el-option v-for="tpl in templates" :key="tpl.id" :label="tpl.name" :value="tpl.id" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('advancedModule.subscription.frequencyLabel')" required>
          <el-select v-model="subForm.frequency" style="width: 100%">
            <el-option :label="t('advancedModule.subscription.daily')" value="DAILY" />
            <el-option :label="t('advancedModule.subscription.weekly')" value="WEEKLY" />
            <el-option :label="t('advancedModule.subscription.monthly')" value="MONTHLY" />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('advancedModule.subscription.recipients')" required>
          <el-input
            v-model="subForm.recipientsText"
            :placeholder="t('advancedModule.subscription.recipientsPlaceholder')"
            type="textarea"
            :rows="2"
          />
        </el-form-item>
        <el-form-item :label="t('advancedModule.subscription.exportFormatLabel')" required>
          <el-select v-model="subForm.export_format" style="width: 100%">
            <el-option label="xlsx" value="xlsx" />
            <el-option label="docx" value="docx" />
          </el-select>
        </el-form-item>
        <el-form-item v-if="editingId" :label="t('common.enable')">
          <el-switch v-model="subForm.is_enabled" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="subDialogVisible = false">{{ t('common.cancel') }}</el-button>
        <el-button type="primary" :loading="subSaving" @click="handleSave">{{
          t('common.save')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, onMounted } from 'vue';
import { msg } from '@/utils/message';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
import { isGlobalErrorShown } from '@/api/request';
import { useI18n } from 'vue-i18n';
import {
  getSubscriptionList,
  createSubscription,
  updateSubscription,
  deleteSubscription,
  toggleSubscription,
  sendSubscriptionNow,
  getAvailableFields,
  previewReport,
  getReportTemplateList,
  type ReportSubscription,
  type ReportField,
  type ReportPreviewResult,
} from '@/api/report-enhanced';
// getReportTemplateList 出参 items 的元素类型（report-templates.ts 定义，含 id/name）
import type { ReportTemplate as TemplateItem } from '@/api/report-templates';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);
const innerTab = ref('subscriptions');

// ===== 订阅管理 =====
const subscriptions = ref<ReportSubscription[]>([]);
const subLoading = ref(false);
const subDialogVisible = ref(false);
const subSaving = ref(false);
const editingId = ref<number | null>(null);

/** 订阅弹窗标题：新建态与编辑态各一句（editingId 为空即新建态）。 */
const subDialogTitle = computed(() =>
  editingId.value
    ? t('advancedModule.subscription.editTitle')
    : t('advancedModule.subscription.createTitle')
);

// ===== 报表模板列表：订阅行的 template_id 是数字外键，展示时映射为模板名 =====
const templates = ref<TemplateItem[]>([]);
const templateNameMap = computed(() => new Map(templates.value.map(tpl => [tpl.id, tpl.name])));
const templateName = (id: number) => templateNameMap.value.get(id) ?? '-';

async function loadTemplates() {
  try {
    const res = await getReportTemplateList({ page: 1, page_size: 100 });
    templates.value = res.data.items;
  } catch (e: unknown) {
    logAuxLoadFailure(t('advancedModule.subscription.loadTemplatesFailed'), e);
  }
}

// 字段键逐字对齐后端 CreateSubscriptionRequest/UpdateSubscriptionRequest：
// frequency 取值 DAILY/WEEKLY/MONTHLY（service 严格校验）；无 schedule_time —— 后端不落库该概念，
// 下次执行时间由频率推算（next_run_at）。
const subForm = reactive({
  name: '',
  template_id: 1,
  frequency: 'DAILY',
  recipientsText: '',
  export_format: 'xlsx',
  is_enabled: true,
});

const scheduleLabel = (s: string) =>
  ({
    DAILY: t('advancedModule.subscription.daily'),
    WEEKLY: t('advancedModule.subscription.weekly'),
    MONTHLY: t('advancedModule.subscription.monthly'),
  })[s] ?? s;

async function loadSubscriptions() {
  subLoading.value = true;
  try {
    const res = await getSubscriptionList({ page: 1, page_size: 50 });
    subscriptions.value = res.data.items;
  } catch (e: unknown) {
    logAuxLoadFailure(t('advancedModule.subscription.loadListFailed'), e);
  } finally {
    subLoading.value = false;
  }
}

const openCreate = () => {
  editingId.value = null;
  Object.assign(subForm, {
    name: '',
    // 无模板时不塞裸数字 1（后端会报模板不存在 404 并把页面打进 ErrorBoundary）
    template_id: templates.value[0]?.id ?? (0 as number),
    frequency: 'DAILY',
    recipientsText: '',
    export_format: 'xlsx',
    is_enabled: true,
  });
  subDialogVisible.value = true;
};

const openEdit = (row: ReportSubscription) => {
  editingId.value = row.id;
  Object.assign(subForm, {
    name: row.name,
    template_id: row.template_id,
    frequency: row.frequency,
    recipientsText: row.recipients.join(','),
    export_format: row.export_format,
    is_enabled: row.is_enabled,
  });
  subDialogVisible.value = true;
};

const handleSave = async () => {
  const recipients = subForm.recipientsText
    .split(/[,;，；]/)
    .map(s => s.trim())
    .filter(Boolean);
  if (!subForm.name.trim() || !subForm.template_id || recipients.length === 0) {
    ElMessage.warning(t('advancedModule.subscription.fillRequired'));
    return;
  }
  if (templates.value.length === 0) {
    ElMessage.warning(t('advancedModule.subscription.noTemplateHint'));
    return;
  }
  subSaving.value = true;
  try {
    if (editingId.value) {
      // 后端 UpdateSubscriptionRequest 不含 template_id/parameters：仅提交可更新字段
      await updateSubscription(editingId.value, {
        name: subForm.name.trim(),
        frequency: subForm.frequency,
        recipients,
        export_format: subForm.export_format,
        is_enabled: subForm.is_enabled,
      });
      msg.success('legacyNotice91');
    } else {
      // parameters/is_enabled 为后端可选字段，本表单不采集，不发送（避免死键）
      await createSubscription({
        name: subForm.name.trim(),
        template_id: subForm.template_id,
        frequency: subForm.frequency,
        recipients,
        export_format: subForm.export_format,
      });
      msg.success('legacyNotice89');
    }
    subDialogVisible.value = false;
    await loadSubscriptions();
  } catch (e: unknown) {
    if (!isDialogDismissal(e) && !isGlobalErrorShown(e)) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error((e as Error).message || t('advancedModule.subscription.loadListFailed'));
      }
    }
  } finally {
    subSaving.value = false;
  }
};

const handleToggle = async (row: ReportSubscription) => {
  try {
    // 后端 ToggleSubscriptionDto 必填 enabled（目标状态）：按钮文案即用户意图，取当前状态的相反值。
    const res = await toggleSubscription(row.id, !row.is_enabled);
    ElMessage.success(
      res.data?.is_enabled
        ? t('advancedModule.subscription.enabledMsg')
        : t('advancedModule.subscription.disabledMsg')
    );
    await loadSubscriptions();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('common.failed'));
    }
  }
};

const handleSendNow = async (row: ReportSubscription) => {
  try {
    await ElMessageBox.confirm(
      t('advancedModule.subscription.sendNowConfirm', { id: row.id }),
      t('common.confirm')
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('SubscriptionPanel.handleSendNow', error);
  }
  try {
    await sendSubscriptionNow(row.id);
    msg.success('legacyNotice65');
    await loadSubscriptions();
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('advancedModule.subscription.sendFailed'));
    }
  }
};

const handleDelete = async (row: ReportSubscription) => {
  try {
    await ElMessageBox.confirm(
      t('advancedModule.subscription.deleteConfirm', { id: row.id }),
      t('common.confirm'),
      { type: 'warning' }
    );
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('SubscriptionPanel.handleDelete', error);
  }
  try {
    await deleteSubscription(row.id);
    msg.success('legacyNotice90');
    await loadSubscriptions();
  } catch (e) {
    if (!isDialogDismissal(e)) {
      if (!isGlobalErrorShown(e)) {
        ElMessage.error((e as Error).message || t('advancedModule.subscription.deleteFailed'));
      }
    }
  }
};

// ===== 字段查询 =====
const fieldType = ref('sales');
const fieldLoading = ref(false);
const fields = ref<ReportField[]>([]);

async function loadFields() {
  fieldLoading.value = true;
  try {
    const res = await getAvailableFields(fieldType.value);
    // 后端 data 为 { template_type, fields }，列表在 fields 键
    fields.value = res.data.fields;
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('advancedModule.subscription.loadFieldsFailed'));
    }
  } finally {
    fieldLoading.value = false;
  }
}

// ===== 增强预览 =====
const previewTemplateId = ref('');
const previewLoading = ref(false);
const previewResult = ref<ReportPreviewResult | null>(null);

// 直接绑后端真实键：columns=string[]，data=string[][]（每行是按列序的字符串数组）。
// 未加载时 previewResult 为 null 才回退空数组；已加载载荷的列/行不做 `?? []` 兜底，
// 以免形状异常被静默吞成空集。
const previewColumns = computed<string[]>(() =>
  previewResult.value ? previewResult.value.columns : []
);
const previewRows = computed<string[][]>(() =>
  previewResult.value ? previewResult.value.data : []
);

async function loadPreview() {
  const id = Number(previewTemplateId.value);
  if (!id) {
    msg.warning('legacyNotice125');
    return;
  }
  previewLoading.value = true;
  try {
    const res = await previewReport(id);
    // 后端成功响应恒含 data，直接赋值；不用 `?? null` 掩盖契约形状问题。
    previewResult.value = res.data;
  } catch (e) {
    if (!isGlobalErrorShown(e)) {
      ElMessage.error((e as Error).message || t('advancedModule.subscription.previewFailed'));
    }
  } finally {
    previewLoading.value = false;
  }
}

onMounted(() => {
  loadSubscriptions();
  loadTemplates();
});
</script>

<style scoped>
.subscription-panel {
  min-width: 0;
  max-width: 100%;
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
.subscription-panel--phone :deep(.el-button) {
  min-width: 44px;
  min-height: 44px;
  white-space: normal;
}
.subscription-panel--phone :deep(.el-select__wrapper),
.subscription-panel--phone :deep(.el-input__wrapper) {
  min-height: 44px;
}
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  margin-bottom: 12px;
}
.section-block {
  margin-bottom: 24px;
}
.section-block h4 {
  margin: 0 0 8px;
}
.w-full {
  width: 100%;
}
.preview-total {
  color: var(--el-text-color-secondary);
  font-size: 12px;
  margin: 8px 0 0;
}
</style>
