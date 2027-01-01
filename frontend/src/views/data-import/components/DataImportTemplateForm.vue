<!--
  DataImportTemplateForm.vue - 数据导入模板新建/编辑对话框
  拆分自 data-import/index.vue（P14 批 2 I-3 ）
  P9-3 批次 F Pattern A 重构：本地 reactive 镜像 + watch 同步 + emit 整体覆盖父组件
  行为完全保持一致（仅结构重构）
-->
<template>
  <el-dialog
    :model-value="visible"
    :title="
      localForm.id
        ? t('dataImport.templateForm.editTitle')
        : t('dataImport.templateForm.createTitle')
    "
    width="800px"
    :aria-label="
      localForm.id
        ? t('dataImport.templateForm.editAriaLabel')
        : t('dataImport.templateForm.createAriaLabel')
    "
    @update:model-value="(v: boolean) => emit('update:visible', v)"
  >
    <el-form
      ref="formRef"
      :model="localForm"
      :rules="rules"
      label-width="100px"
      :aria-label="t('dataImport.templateForm.formAriaLabel')"
    >
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('dataImport.templateForm.templateCode')" prop="template_code">
            <el-input
              :model-value="(localForm.template_code as string) || ''"
              :disabled="!!localForm.id"
              :placeholder="t('dataImport.templateForm.templateCodePlaceholder')"
              @update:model-value="
                (v: string) => {
                  localForm.template_code = v;
                  syncFormToParent();
                }
              "
            />
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('dataImport.templateForm.templateName')" prop="template_name">
            <el-input
              :model-value="(localForm.template_name as string) || ''"
              :placeholder="t('dataImport.templateForm.templateNamePlaceholder')"
              @update:model-value="
                (v: string) => {
                  localForm.template_name = v;
                  syncFormToParent();
                }
              "
            />
          </el-form-item>
        </el-col>
      </el-row>
      <el-row :gutter="20">
        <el-col :span="12">
          <el-form-item :label="t('dataImport.templateForm.module')" prop="module">
            <el-select
              :model-value="(localForm.module as string) || ''"
              :placeholder="t('dataImport.templateForm.modulePlaceholder')"
              style="width: 100%"
              @update:model-value="
                (v: string) => {
                  localForm.module = v;
                  syncFormToParent();
                }
              "
            >
              <el-option :label="t('dataImport.templateForm.moduleCustomer')" value="customer" />
              <el-option :label="t('dataImport.templateForm.moduleSupplier')" value="supplier" />
              <el-option :label="t('dataImport.templateForm.moduleProduct')" value="product" />
              <el-option :label="t('dataImport.templateForm.moduleInventory')" value="inventory" />
              <el-option :label="t('dataImport.templateForm.moduleSales')" value="sales" />
              <el-option :label="t('dataImport.templateForm.modulePurchase')" value="purchase" />
              <el-option :label="t('dataImport.templateForm.moduleFinance')" value="finance" />
            </el-select>
          </el-form-item>
        </el-col>
        <el-col :span="12">
          <el-form-item :label="t('dataImport.templateForm.fileFormat')" prop="file_format">
            <el-select
              :model-value="(localForm.file_format as string) || ''"
              :placeholder="t('dataImport.templateForm.fileFormatPlaceholder')"
              style="width: 100%"
              @update:model-value="
                (v: string) => {
                  localForm.file_format = v;
                  syncFormToParent();
                }
              "
            >
              <!-- 数据导入模板固定为 xlsx 格式，与后端 import_export_service 的模板口径一致。 -->
              <el-option label="Excel" value="xlsx" />
            </el-select>
          </el-form-item>
        </el-col>
      </el-row>
      <el-form-item :label="t('dataImport.templateForm.description')" prop="description">
        <el-input
          :model-value="(localForm.description as string) || ''"
          type="textarea"
          :rows="3"
          :placeholder="t('dataImport.templateForm.descriptionPlaceholder')"
          @update:model-value="
            (v: string) => {
              localForm.description = v;
              syncFormToParent();
            }
          "
        />
      </el-form-item>
      <el-form-item :label="t('dataImport.templateForm.columnsConfig')" prop="columns">
        <div class="import-columns-editor">
          <div class="import-columns-toolbar">
            <el-button size="small" @click="addColumn">{{
              t('dataImport.templateForm.columnAddRow')
            }}</el-button>
            <el-button size="small" @click="copyColumn">{{
              t('dataImport.templateForm.columnCopyRow')
            }}</el-button>
            <span class="import-columns-hint">{{
              t('dataImport.templateForm.columnPasteHint')
            }}</span>
          </div>
          <el-table
            :data="columnRows"
            border
            size="small"
            :aria-label="t('dataImport.templateForm.columnAria')"
          >
            <el-table-column type="index" label="#" width="48" align="center" />
            <el-table-column :label="t('dataImport.templateForm.columnKey')" min-width="120">
              <template #default="{ row, $index }">
                <el-input
                  v-model="row.key"
                  :class="{ 'is-invalid': row.errors.key }"
                  @input="row.errors.key = ''"
                  @paste="onColumnPaste($event, $index)"
                />
                <div v-if="row.errors.key" class="import-columns-error">
                  {{ row.errors.key }}
                </div>
              </template>
            </el-table-column>
            <el-table-column :label="t('dataImport.templateForm.columnLabel')" min-width="120">
              <template #default="{ row, $index }">
                <el-input
                  v-model="row.label"
                  :class="{ 'is-invalid': row.errors.label }"
                  @input="row.errors.label = ''"
                  @paste="onColumnPaste($event, $index)"
                />
                <div v-if="row.errors.label" class="import-columns-error">
                  {{ row.errors.label }}
                </div>
              </template>
            </el-table-column>
            <el-table-column :label="t('dataImport.templateForm.columnType')" min-width="120">
              <template #default="{ row }">
                <el-select
                  v-model="row.type"
                  class="import-columns-type"
                  :class="{ 'is-invalid': row.errors.type }"
                  @change="row.errors.type = ''"
                >
                  <el-option
                    v-for="option in IMPORT_COLUMN_TYPES"
                    :key="option"
                    :label="option"
                    :value="option"
                  />
                </el-select>
                <div v-if="row.errors.type" class="import-columns-error">
                  {{ row.errors.type }}
                </div>
              </template>
            </el-table-column>
            <el-table-column
              :label="t('dataImport.templateForm.columnRequired')"
              min-width="90"
              align="center"
            >
              <template #default="{ row }">
                <el-switch v-model="row.required" />
              </template>
            </el-table-column>
            <el-table-column
              :label="t('dataImport.templateForm.columnOperation')"
              width="76"
              align="center"
            >
              <template #default="{ $index }">
                <el-button link type="danger" size="small" @click="removeColumn($index)">
                  {{ t('dataImport.templateForm.columnDeleteRow') }}
                </el-button>
              </template>
            </el-table-column>
          </el-table>
          <div v-if="columnGeneralError" class="import-columns-error">
            {{ columnGeneralError }}
          </div>
        </div>
      </el-form-item>
    </el-form>
    <template #footer>
      <el-button @click="emit('update:visible', false)">{{
        t('dataImport.templateForm.cancel')
      }}</el-button>
      <el-button type="primary" :loading="submitLoading" @click="emit('submit')">{{
        t('dataImport.templateForm.confirm')
      }}</el-button>
    </template>
  </el-dialog>
</template>

<script setup lang="ts">
import { ref, reactive, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { FormInstance, FormRules } from 'element-plus';
import type { DataImportTemplateFormData } from '../composables/useDiProc';
import { IMPORT_COLUMN_TYPES, type ImportColumn } from '@/api/data-import';

const { t } = useI18n({ useScope: 'global' });

// 表单默认值
const DEFAULT_FORM: DataImportTemplateFormData = {
  id: undefined,
  template_code: '',
  template_name: '',
  description: '',
  module: 'customer',
  file_format: 'xlsx',
  columns: [],
  sample_data: [],
  status: 'active',
};

/**
 * 模板表单组件
 */
const props = defineProps<{
  // 可见性
  visible: boolean;
  // 表单数据（由父组件管理，子组件通过 emit('update:form') 整体回写）
  form?: DataImportTemplateFormData;
  // 验证规则
  rules: FormRules;
  // 提交加载
  submitLoading: boolean;
}>();

const emit = defineEmits<{
  'update:visible': [v: boolean];
  // 整体回写表单数据（父组件监听后 Object.assign 到自己的 form）
  'update:form': [form: DataImportTemplateFormData];
  submit: [];
}>();

// 表单 ref
const formRef = ref<FormInstance>();

/** 列配置可编辑行（提交时映射为后端 ImportColumn） */
interface ColumnRow {
  key: string;
  label: string;
  type: ImportColumn['type'];
  required: boolean;
  errors: { key?: string; label?: string; type?: string };
}

const createColumnRow = (): ColumnRow => ({
  key: '',
  label: '',
  type: 'string',
  required: false,
  errors: {},
});

const toColumn = (row: ColumnRow): ImportColumn => ({
  key: row.key.trim(),
  label: row.label.trim(),
  type: row.type,
  required: row.required,
});

const normalizeColumns = (columns: unknown[]): ColumnRow[] =>
  columns.map(column => {
    const source = (column ?? {}) as Partial<ImportColumn>;
    return {
      key: source.key ?? '',
      label: source.label ?? '',
      type: (IMPORT_COLUMN_TYPES as readonly unknown[]).includes(source.type)
        ? (source.type as ImportColumn['type'])
        : 'string',
      required: source.required === true,
      errors: {},
    };
  });

// 本地镜像：避免直接修改 prop 触发 vue/no-mutating-props
const localForm = reactive<DataImportTemplateFormData>({
  ...(props.form ?? DEFAULT_FORM),
});

const columnRows = ref<ColumnRow[]>(normalizeColumns(localForm.columns ?? []));
const columnGeneralError = ref('');

// 父组件 form 变化时同步到本地（如打开编辑对话框时重新赋值）
watch(
  () => props.form,
  newForm => {
    if (!newForm) return;
    const otherFields = { ...newForm };
    const formColumns = Array.isArray(newForm.columns) ? newForm.columns : [];
    delete otherFields.columns;
    Object.assign(localForm, otherFields);
    const current = JSON.stringify(columnRows.value.map(toColumn));
    if (JSON.stringify(formColumns) !== current) {
      columnRows.value = normalizeColumns(formColumns);
      columnGeneralError.value = '';
    }
  },
  { deep: true }
);

/** 列配置变更后同步回表单并回写父组件 */
const syncColumnRows = () => {
  columnGeneralError.value = '';
  localForm.columns = columnRows.value.map(toColumn);
  syncFormToParent();
};

const addColumn = () => {
  columnRows.value = [...columnRows.value, createColumnRow()];
  syncColumnRows();
};

const copyColumn = () => {
  const last = columnRows.value[columnRows.value.length - 1] ?? createColumnRow();
  columnRows.value = [
    ...columnRows.value,
    {
      key: last.key,
      label: last.label,
      type: last.type,
      required: last.required,
      errors: {},
    },
  ];
  syncColumnRows();
};

const removeColumn = (index: number) => {
  columnRows.value = columnRows.value.filter((_, i) => i !== index);
  syncColumnRows();
};

const COLUMN_PASTE_FIELDS = ['key', 'label', 'type'] as const;

const onColumnPaste = (event: ClipboardEvent, startIndex: number) => {
  const text = event.clipboardData?.getData('text');
  if (!text) return;
  const lines = text
    .replace(/\r\n/g, '\n')
    .split('\n')
    .filter(line => line.trim() !== '');
  if (lines.length === 0) return;
  const parsed = lines.map(line =>
    (line.includes('\t') ? line.split('\t') : line.split(',')).map(cell => cell.trim())
  );
  if (parsed.length === 1 && parsed[0].length === 1) return;
  event.preventDefault();
  columnGeneralError.value = '';
  const next = columnRows.value.map(row => ({ ...row, errors: {} as ColumnRow['errors'] }));
  parsed.forEach((cells, offset) => {
    const index = startIndex + offset;
    while (next.length <= index) next.push(createColumnRow());
    COLUMN_PASTE_FIELDS.forEach((field, col) => {
      const value = cells[col];
      if (value === undefined) return;
      if (field === 'type') {
        next[index].type = (IMPORT_COLUMN_TYPES as readonly unknown[]).includes(value)
          ? (value as ImportColumn['type'])
          : 'string';
        return;
      }
      next[index][field] = value;
    });
    next[index].required = cells[3] === 'true';
  });
  columnRows.value = next;
  syncColumnRows();
};

/** 逐行校验列配置，返回是否全部合法（错误写入对应单元格下方红字） */
const validateColumns = (): boolean => {
  columnGeneralError.value = '';
  if (!columnRows.value.length) {
    columnGeneralError.value = t('dataImport.templateForm.columnAtLeastOneRow');
    return false;
  }
  let valid = true;
  columnRows.value.forEach((row, index) => {
    row.errors = {};
    if (!row.key.trim()) {
      row.errors.key = t('dataImport.templateForm.columnRowRequired', {
        row: index + 1,
        field: t('dataImport.templateForm.columnKey'),
      });
      valid = false;
    }
    if (!row.label.trim()) {
      row.errors.label = t('dataImport.templateForm.columnRowRequired', {
        row: index + 1,
        field: t('dataImport.templateForm.columnLabel'),
      });
      valid = false;
    }
    if (!(IMPORT_COLUMN_TYPES as readonly unknown[]).includes(row.type)) {
      row.errors.type = t('dataImport.templateForm.columnRowRequired', {
        row: index + 1,
        field: t('dataImport.templateForm.columnType'),
      });
      valid = false;
    }
  });
  return valid;
};

/** 同步表单到父组件（深拷贝避免外部引用被意外修改） */
const syncFormToParent = () => {
  emit('update:form', { ...localForm });
};

// 暴露给父组件访问
defineExpose({ formRef, validateColumns });
</script>

<style scoped>
.import-columns-editor {
  width: 100%;
}
.import-columns-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.import-columns-hint {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}
.import-columns-type {
  width: 100%;
}
.import-columns-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.import-columns-editor :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}
</style>
