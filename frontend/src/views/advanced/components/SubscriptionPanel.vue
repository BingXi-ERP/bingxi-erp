<template>
  <div class="subscription-panel" :class="{ 'subscription-panel--phone': isPhone }">
    <el-tabs v-model="innerTab">
      <el-tab-pane :label="t('advancedModule.tabSubscription')" name="subscriptions">
        <div class="toolbar">
          <el-button type="primary" @click="openCreate">新建订阅</el-button>
          <el-button plain @click="loadSubscriptions">刷新</el-button>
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
                  <dd>{{ row.template_id }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.frequency') }}</dt>
                  <dd>
                    <el-tag>{{ scheduleLabel(row.frequency) }}</el-tag>
                  </dd>
                </div>
                <div>
                  <dt>收件人</dt>
                  <dd>{{ row.recipients.join('；') || '-' }}</dd>
                </div>
                <div>
                  <dt>{{ t('advancedModule.subscription.exportFormat') }}</dt>
                  <dd>{{ row.export_format }}</dd>
                </div>
                <div>
                  <dt>状态</dt>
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
                <el-button link type="primary" @click="openEdit(row)">编辑</el-button>
                <el-button link @click="handleToggle(row)">{{
                  row.is_enabled ? t('advancedModule.subscription.inactive') : t('common.enable')
                }}</el-button>
                <el-button link type="success" @click="handleSendNow(row)">立即发送</el-button>
                <el-button link type="danger" @click="handleDelete(row)">删除</el-button>
              </div>
            </li>
          </ul>
          <el-empty
            v-if="!subLoading && subscriptions.length === 0"
            :description="t('components.v2Table.empty')"
          />
        </section>
        <el-table v-else v-loading="subLoading" :data="subscriptions" border>
          <el-table-column prop="id" label="ID" width="70" />
          <el-table-column
            prop="name"
            :label="t('advancedModule.subscription.name')"
            min-width="140"
            show-overflow-tooltip
          />
          <el-table-column
            prop="template_id"
            :label="t('advancedModule.subscription.templateId')"
            width="110"
          />
          <el-table-column
            prop="frequency"
            :label="t('advancedModule.subscription.frequency')"
            width="90"
          >
            <template #default="{ row }">
              <el-tag>{{ scheduleLabel(row.frequency) }}</el-tag>
            </template>
          </el-table-column>
          <el-table-column label="收件人" min-width="180" show-overflow-tooltip>
            <template #default="{ row }">{{ row.recipients.join('；') || '-' }}</template>
          </el-table-column>
          <el-table-column
            prop="export_format"
            :label="t('advancedModule.subscription.exportFormat')"
            width="90"
          />
          <el-table-column label="状态" width="90">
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
          <el-table-column label="操作" width="250" fixed="right">
            <template #default="{ row }">
              <el-button link type="primary" size="small" @click="openEdit(row)">编辑</el-button>
              <el-button link size="small" @click="handleToggle(row)">{{
                row.is_enabled ? t('advancedModule.subscription.inactive') : t('common.enable')
              }}</el-button>
              <el-button link type="success" size="small" @click="handleSendNow(row)"
                >立即发送</el-button
              >
              <el-button link type="danger" size="small" @click="handleDelete(row)">删除</el-button>
            </template>
          </el-table-column>
        </el-table>
      </el-tab-pane>

      <el-tab-pane label="字段与预览" name="preview">
        <div class="section-block">
          <h4>可用字段查询</h4>
          <div class="toolbar">
            <el-select v-model="fieldType" style="width: 180px" placeholder="模板类型">
              <el-option label="sales" value="sales" />
              <el-option label="inventory" value="inventory" />
              <el-option label="production" value="production" />
              <el-option label="finance" value="finance" />
              <el-option label="customer" value="customer" />
            </el-select>
            <el-button type="primary" plain :loading="fieldLoading" @click="loadFields">
              查询字段
            </el-button>
          </div>
          <template v-if="fields.length">
            <section v-if="isPhone" class="subscription-mobile fields-mobile">
              <ul class="card-list" aria-label="可用字段列表">
                <li v-for="(row, index) in fields" :key="row.key + '-' + index" class="card-item">
                  <dl class="card-fields">
                    <div>
                      <dt>字段键</dt>
                      <dd>{{ row.key }}</dd>
                    </div>
                    <div>
                      <dt>名称</dt>
                      <dd>{{ row.label }}</dd>
                    </div>
                    <div>
                      <dt>类型</dt>
                      <dd>{{ row.type }}</dd>
                    </div>
                    <div>
                      <dt>可排序</dt>
                      <dd>{{ row.sortable ? '是' : '否' }}</dd>
                    </div>
                  </dl>
                </li>
              </ul>
            </section>
            <el-table v-else :data="fields" border size="small">
              <el-table-column prop="key" label="字段键" min-width="140" />
              <el-table-column prop="label" label="名称" min-width="140" />
              <el-table-column prop="type" label="类型" width="100" />
              <el-table-column label="可排序" width="90">
                <template #default="{ row }">{{ row.sortable ? '是' : '否' }}</template>
              </el-table-column>
            </el-table>
          </template>
        </div>

        <div class="section-block">
          <h4>增强报表预览</h4>
          <div class="toolbar">
            <el-input v-model="previewTemplateId" placeholder="模板 ID" style="width: 140px" />
            <el-button type="primary" plain :loading="previewLoading" @click="loadPreview">
              预览
            </el-button>
          </div>
          <template v-if="previewResult">
            <section v-if="isPhone" class="subscription-mobile preview-mobile">
              <ul class="card-list" aria-label="增强报表预览">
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
            <el-table v-else :data="previewRows" border size="small" max-height="360">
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
            <p class="preview-total">共 {{ previewResult.total }} 行</p>
          </template>
        </div>
      </el-tab-pane>
    </el-tabs>

    <el-dialog
      v-model="subDialogVisible"
      :title="editingId ? '编辑订阅' : '新建订阅'"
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
        <el-form-item label="模板 ID" required>
          <!-- 后端 UpdateSubscriptionRequest 无 template_id：编辑态模板不可改 -->
          <NumericInput
            v-model="subForm.template_id"
            :disabled="!!editingId"
            class="w-full"
            :min="1"
          />
        </el-form-item>
        <el-form-item label="发送周期" required>
          <el-select v-model="subForm.frequency" style="width: 100%">
            <el-option :label="t('advancedModule.subscription.daily')" value="DAILY" />
            <el-option :label="t('advancedModule.subscription.weekly')" value="WEEKLY" />
            <el-option :label="t('advancedModule.subscription.monthly')" value="MONTHLY" />
          </el-select>
        </el-form-item>
        <el-form-item label="收件人" required>
          <el-input
            v-model="subForm.recipientsText"
            placeholder="多个邮箱用英文逗号分隔"
            type="textarea"
            :rows="2"
          />
        </el-form-item>
        <el-form-item label="导出格式" required>
          <el-select v-model="subForm.export_format" style="width: 100%">
            <el-option label="xlsx" value="xlsx" />
            <el-option label="docx" value="docx" />
          </el-select>
        </el-form-item>
        <el-form-item v-if="editingId" label="启用">
          <el-switch v-model="subForm.is_enabled" />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="subDialogVisible = false">取消</el-button>
        <el-button type="primary" :loading="subSaving" @click="handleSave">保存</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, onMounted } from 'vue';
import { msg } from '@/utils/message';
import NumericInput from '@/components/NumericInput.vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { logAuxLoadFailure } from '@/utils/logger';
import { ElMessage, ElMessageBox } from 'element-plus';
import { isDialogDismissal, rethrowNonDismissal } from '@/utils/monitor';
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
  type ReportSubscription,
  type ReportField,
  type ReportPreviewResult,
} from '@/api/report-enhanced';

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
    logAuxLoadFailure('加载订阅列表失败', e);
  } finally {
    subLoading.value = false;
  }
}

const openCreate = () => {
  editingId.value = null;
  Object.assign(subForm, {
    name: '',
    template_id: 1,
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
    ElMessage.error((e as Error).message || '操作失败');
  }
};

const handleSendNow = async (row: ReportSubscription) => {
  try {
    await ElMessageBox.confirm(`立即发送订阅 #${row.id}？`, '确认');
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('SubscriptionPanel.handleSendNow', error);
  }
  try {
    await sendSubscriptionNow(row.id);
    msg.success('legacyNotice65');
    await loadSubscriptions();
  } catch (e) {
    ElMessage.error((e as Error).message || '发送失败');
  }
};

const handleDelete = async (row: ReportSubscription) => {
  try {
    await ElMessageBox.confirm(`确认删除订阅 #${row.id}？`, '确认', { type: 'warning' });
  } catch (error: unknown) {
    if (isDialogDismissal(error)) return;
    rethrowNonDismissal('SubscriptionPanel.handleDelete', error);
  }
  try {
    await deleteSubscription(row.id);
    msg.success('legacyNotice90');
    await loadSubscriptions();
  } catch (e) {
    if (!isDialogDismissal(e)) ElMessage.error((e as Error).message || '删除失败');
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
    ElMessage.error((e as Error).message || '查询字段失败');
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
    ElMessage.error((e as Error).message || '预览失败');
  } finally {
    previewLoading.value = false;
  }
}

onMounted(() => {
  loadSubscriptions();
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
