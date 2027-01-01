<!--
  PrintDocumentDialog.vue - 从业务单据发起本机浏览器打印（前端本地打印）

  调用方：单据查看/详情面（如销售订单详情对话框），传入 docType（后端 print_service 支持的单据
  类型键）、docId（该行真实主键）、可选 docLabel（单据号，仅用于界面回显）与可选 variables
  （模板变量，由调用方用真实单据数据填充）。
  数据来源：GET /print-templates 取该 docType 的启用模板。
  提交：POST /print-templates/{id}/preview 取模板渲染出的打印 HTML，再经
  frontend/src/utils/local-print.ts 载入隐藏 iframe 并调用 window.print() 完成本机打印。
  不再 POST /print-tasks 触发服务器 lp 命令；后端打印模板/预览能力保留。
-->
<template>
  <el-dialog
    :model-value="visible"
    :title="t('printDialog.title')"
    width="520px"
    :aria-label="t('printDialog.dialogAriaLabel')"
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <el-form :model="form" :aria-label="t('printDialog.formAriaLabel')" label-width="110px">
      <el-form-item :label="t('printDialog.document')">
        <el-input :model-value="docLabel || String(docId ?? '')" readonly />
      </el-form-item>
      <el-form-item :label="t('printDialog.template')" prop="template_id">
        <el-select
          v-model="form.template_id"
          :placeholder="t('printDialog.templatePlaceholder')"
          :loading="templatesLoading"
          style="width: 100%"
          filterable
        >
          <el-option
            v-for="tpl in templateOptions"
            :key="tpl.id"
            :label="tpl.template_name"
            :value="tpl.id"
          />
        </el-select>
      </el-form-item>
    </el-form>

    <el-alert v-if="blockingHint" type="warning" :closable="false" show-icon>
      {{ blockingHint }}
    </el-alert>

    <template #footer>
      <el-button @click="emit('update:visible', false)">{{ t('common.cancel') }}</el-button>
      <el-button
        v-permission="PERMISSIONS.PRINT_TASK_CREATE"
        type="primary"
        :loading="submitting"
        :disabled="!canSubmit"
        @click="handleSubmit"
      >
        {{ t('printDialog.submit') }}
      </el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { ElMessage } from 'element-plus';
import {
  getPrintTemplateList,
  previewPrintTemplate,
  type PrintTemplate,
} from '@/api/print-templates';
import { PERMISSIONS } from '@/constants/permissions';
import { printLocalHtml } from '@/utils/local-print';
import { logAuxLoadFailure } from '@/utils/logger';
import { isGlobalErrorShown } from '@/api/global-error-mark';

const { t } = useI18n({ useScope: 'global' });

const props = defineProps<{
  visible: boolean;
  /** 后端 print_service 支持的单据类型键，与所选模板的 doc_type 一致 */
  docType: string;
  /** 要打的那一张单据的真实主键；缺失即组件用法错误，提交被禁用 */
  docId: number | null;
  /** 单据号等人类可读标识，仅用于界面回显与打印任务名 */
  docLabel?: string;
  /** 模板变量：调用方以真实单据数据填充，预览端点按 {{key}} 占位符替换 */
  variables?: Record<string, unknown>;
}>();

const emit = defineEmits<{
  'update:visible': [value: boolean];
}>();

const templates = ref<PrintTemplate[]>([]);
const templatesLoading = ref(false);
const submitting = ref(false);

const form = reactive({
  template_id: undefined as number | undefined,
});

/** 该单据类型下「启用」的模板：停用的模板后端不会用于渲染，列出即误导 */
const templateOptions = computed(() =>
  templates.value.filter(tpl => tpl.doc_type === props.docType && tpl.status === 'active')
);

/** 不可提交时给出行内提示（fail-visible，不静默禁用后让用户猜原因） */
const blockingHint = computed(() => {
  if (!props.docId) return t('printDialog.missingDocument');
  if (props.visible && !templatesLoading.value && templateOptions.value.length === 0)
    return t('printDialog.noActiveTemplate');
  if (
    !templatesLoading.value &&
    form.template_id != null &&
    !templateOptions.value.some(tpl => tpl.id === form.template_id)
  )
    return t('printDialog.selectedTemplateUnavailable');
  return '';
});

const canSubmit = computed(
  () =>
    !!props.docId &&
    !templatesLoading.value &&
    !submitting.value &&
    templateOptions.value.some(tpl => tpl.id === form.template_id) &&
    !blockingHint.value
);

const loadAux = async () => {
  templatesLoading.value = true;
  try {
    const res = await getPrintTemplateList();
    templates.value = res.data;
  } catch (error: unknown) {
    logAuxLoadFailure('加载打印模板失败:', error);
    templates.value = [];
  } finally {
    templatesLoading.value = false;
  }
};

/** 每次打开都重头采集：上一次的模板选择不得残留在本次对话框 */
watch(
  () => props.visible,
  async v => {
    if (!v) return;
    form.template_id = undefined;
    await loadAux();
    const preferred = templateOptions.value.find(tpl => tpl.is_default) ?? templateOptions.value[0];
    if (preferred) {
      form.template_id = preferred.id;
    }
  }
);

/**
 * 本地打印：取所选模板的渲染 HTML，经隐藏 iframe 调用 window.print()。
 * 不再 POST /print-tasks 触发服务器 lp 命令；失败提示由 local-print 统一给出。
 */
const handleSubmit = async () => {
  if (!canSubmit.value || !props.docId || form.template_id == null) return;
  submitting.value = true;
  try {
    const res = await previewPrintTemplate(form.template_id, props.variables ?? {});
    const html = res.data?.html ?? '';
    await printLocalHtml(html, { jobName: props.docLabel || String(props.docId) });
    emit('update:visible', false);
  } catch (error: unknown) {
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) || t('printDialog.submitFailed')
      );
    }
  } finally {
    submitting.value = false;
  }
};
</script>
