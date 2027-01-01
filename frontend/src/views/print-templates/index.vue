<!--
  print-templates/index.vue - 打印模板管理
  D05 ：接入 useI18n，所有硬编码中文迁移到 locales/zh-CN.ts + en-US.ts
-->
<template>
  <div class="print-templates-page">
    <div class="page-header">
      <h2 class="page-title">{{ $t('printTemplates.title') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="openDialog()">
          <el-icon><Plus /></el-icon>
          {{ $t('printTemplates.create') }}
        </el-button>
      </div>
    </div>

    <el-card shadow="hover">
      <div class="filter-container">
        <el-input
          v-model="listQuery.keyword"
          :placeholder="$t('printTemplates.searchPlaceholder')"
          style="width: 200px"
          clearable
          @clear="handleSearch"
          @keyup.enter="handleSearch"
        />
        <el-select
          v-model="listQuery.module"
          :placeholder="$t('printTemplates.module.placeholder')"
          clearable
          style="width: 120px"
        >
          <el-option :label="$t('printTemplates.module.sales')" value="sales" />
          <el-option :label="$t('printTemplates.module.purchase')" value="purchase" />
          <el-option :label="$t('printTemplates.module.inventory')" value="inventory" />
          <el-option :label="$t('printTemplates.module.finance')" value="finance" />
          <el-option :label="$t('printTemplates.module.production')" value="production" />
          <el-option :label="$t('printTemplates.module.logistics')" value="logistics" />
        </el-select>
        <el-select
          v-model="listQuery.type"
          :placeholder="$t('printTemplates.type.placeholder')"
          clearable
          style="width: 120px"
        >
          <el-option :label="$t('printTemplates.type.order')" value="order" />
          <el-option :label="$t('printTemplates.type.invoice')" value="invoice" />
          <el-option :label="$t('printTemplates.type.receipt')" value="receipt" />
          <el-option :label="$t('printTemplates.type.label')" value="label" />
          <el-option :label="$t('printTemplates.type.report')" value="report" />
          <el-option :label="$t('printTemplates.type.custom')" value="custom" />
        </el-select>
        <el-select
          v-model="listQuery.status"
          :placeholder="$t('printTemplates.status.placeholder')"
          clearable
          style="width: 120px"
        >
          <el-option :label="$t('printTemplates.status.active')" value="active" />
          <el-option :label="$t('printTemplates.status.inactive')" value="inactive" />
        </el-select>
        <el-button type="primary" @click="handleSearch">
          <el-icon><Search /></el-icon>
          {{ $t('printTemplates.search') }}
        </el-button>
      </div>

      <el-table
        v-loading="loading"
        :data="list"
        stripe
        :aria-label="$t('printTemplates.table.ariaLabel')"
      >
        <el-table-column
          prop="template_code"
          :label="$t('printTemplates.table.templateCode')"
          width="140"
        />
        <el-table-column
          prop="template_name"
          :label="$t('printTemplates.table.templateName')"
          min-width="180"
        />
        <el-table-column prop="module" :label="$t('printTemplates.table.module')" width="80">
          <template #default="{ row }">
            {{ getModuleLabel(row.module) }}
          </template>
        </el-table-column>
        <el-table-column prop="type" :label="$t('printTemplates.table.type')" width="80">
          <template #default="{ row }">
            {{ getTypeLabel(row.type) }}
          </template>
        </el-table-column>
        <el-table-column prop="doc_type" :label="$t('printTemplates.table.docType')" width="160">
          <template #default="{ row }">
            {{ getDocTypeLabel(row.doc_type) }}
          </template>
        </el-table-column>
        <el-table-column
          prop="paper_size"
          :label="$t('printTemplates.table.paperSize')"
          width="80"
        />
        <el-table-column
          prop="orientation"
          :label="$t('printTemplates.table.orientation')"
          width="80"
        >
          <template #default="{ row }">
            {{
              row.orientation === 'portrait'
                ? $t('printTemplates.orientation.portrait')
                : $t('printTemplates.orientation.landscape')
            }}
          </template>
        </el-table-column>
        <el-table-column
          prop="is_default"
          :label="$t('printTemplates.table.isDefault')"
          width="80"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="row.is_default ? 'success' : 'info'" size="small">
              {{ row.is_default ? $t('printTemplates.yesNo.yes') : $t('printTemplates.yesNo.no') }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          prop="status"
          :label="$t('printTemplates.table.status')"
          width="80"
          align="center"
        >
          <template #default="{ row }">
            <el-tag :type="row.status === 'active' ? 'success' : 'info'" size="small">
              {{
                row.status === 'active'
                  ? $t('printTemplates.status.active')
                  : $t('printTemplates.status.inactive')
              }}
            </el-tag>
          </template>
        </el-table-column>
        <el-table-column
          :label="$t('printTemplates.table.operation')"
          width="300"
          :fixed="isPhone ? undefined : 'right'"
        >
          <template #default="{ row }">
            <el-button type="primary" link size="small" @click="handlePreview(row)">{{
              $t('printTemplates.table.preview')
            }}</el-button>
            <el-button type="primary" link size="small" @click="handleCopy(row)">{{
              $t('printTemplates.table.copy')
            }}</el-button>
            <el-button
              v-permission="PERMISSIONS.PRINT_TEMPLATE_UPDATE"
              type="primary"
              link
              size="small"
              @click="openDialog(row)"
              >{{ $t('printTemplates.table.edit') }}</el-button
            >
            <el-button
              v-if="!row.is_default"
              type="success"
              link
              size="small"
              @click="handleSetDefault(row)"
              >{{ $t('printTemplates.table.setDefault') }}</el-button
            >
            <el-button
              v-permission="PERMISSIONS.PRINT_TEMPLATE_DELETE"
              type="danger"
              link
              size="small"
              @click="handleDelete(row)"
              >{{ $t('printTemplates.table.delete') }}</el-button
            >
          </template>
        </el-table-column>
      </el-table>

      <div class="pagination-container">
        <el-pagination
          v-if="!loading"
          v-model:current-page="page"
          v-model:page-size="pageSize"
          :page-sizes="[10, 20, 50, 100]"
          :total="total"
          layout="total, sizes, prev, pager, next, jumper"
          :aria-label="$t('printTemplates.paginationAriaLabel')"
          @size-change="handleSizeChange"
          @current-change="handlePageChange"
        />
      </div>
    </el-card>

    <el-dialog
      v-model="dialogVisible"
      :title="
        form.id ? $t('printTemplates.dialog.editTitle') : $t('printTemplates.dialog.createTitle')
      "
      :width="isPhone ? '95%' : '900px'"
      :aria-label="$t('printTemplates.dialog.ariaLabel')"
    >
      <el-form
        ref="formRef"
        :model="form"
        :rules="rules"
        label-width="100px"
        :label-position="isPhone ? 'top' : 'right'"
        :aria-label="$t('printTemplates.dialog.formAriaLabel')"
      >
        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.templateCode')" prop="template_code">
              <el-input
                v-model="form.template_code"
                :disabled="!!form.id"
                :placeholder="$t('printTemplates.dialog.templateCodePlaceholder')"
              />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.templateName')" prop="template_name">
              <el-input
                v-model="form.template_name"
                :placeholder="$t('printTemplates.dialog.templateNamePlaceholder')"
              />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.module')" prop="module">
              <el-select
                v-model="form.module"
                :placeholder="$t('printTemplates.dialog.modulePlaceholder')"
                style="width: 100%"
              >
                <el-option :label="$t('printTemplates.module.sales')" value="sales" />
                <el-option :label="$t('printTemplates.module.purchase')" value="purchase" />
                <el-option :label="$t('printTemplates.module.inventory')" value="inventory" />
                <el-option :label="$t('printTemplates.module.finance')" value="finance" />
                <el-option :label="$t('printTemplates.module.production')" value="production" />
                <el-option :label="$t('printTemplates.module.logistics')" value="logistics" />
              </el-select>
            </el-form-item>
          </el-col>
        </el-row>
        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.type')" prop="type">
              <el-select
                v-model="form.type"
                :placeholder="$t('printTemplates.dialog.typePlaceholder')"
                style="width: 100%"
              >
                <el-option :label="$t('printTemplates.type.order')" value="order" />
                <el-option :label="$t('printTemplates.type.invoice')" value="invoice" />
                <el-option :label="$t('printTemplates.type.receipt')" value="receipt" />
                <el-option :label="$t('printTemplates.type.label')" value="label" />
                <el-option :label="$t('printTemplates.type.report')" value="report" />
                <el-option :label="$t('printTemplates.type.custom')" value="custom" />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.paperSize')" prop="paper_size">
              <el-select
                v-model="form.paper_size"
                :placeholder="$t('printTemplates.dialog.paperSizePlaceholder')"
                style="width: 100%"
              >
                <el-option label="A4" value="A4" />
                <el-option label="A5" value="A5" />
                <el-option label="B5" value="B5" />
                <el-option label="Letter" value="Letter" />
                <el-option :label="$t('printTemplates.type.custom')" value="Custom" />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.orientation')" prop="orientation">
              <el-radio-group v-model="form.orientation">
                <el-radio label="portrait">{{
                  $t('printTemplates.orientation.portrait')
                }}</el-radio>
                <el-radio label="landscape">{{
                  $t('printTemplates.orientation.landscape')
                }}</el-radio>
              </el-radio-group>
            </el-form-item>
          </el-col>
        </el-row>
        <el-row :gutter="20">
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.docType')" prop="doc_type">
              <el-select
                v-model="form.doc_type"
                :placeholder="$t('printTemplates.dialog.docTypePlaceholder')"
                style="width: 100%"
                filterable
              >
                <el-option
                  v-for="opt in docTypeOptions"
                  :key="opt.value"
                  :label="opt.name"
                  :value="opt.value"
                />
              </el-select>
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item :label="$t('printTemplates.dialog.copiesDefault')" prop="copies_default">
              <NumericInput v-model="form.copies_default" :min="1" :max="99" />
            </el-form-item>
          </el-col>
          <el-col :span="8">
            <el-form-item
              :label="$t('printTemplates.dialog.defaultTarget')"
              prop="default_target_name"
            >
              <el-select
                v-model="form.default_target_name"
                :placeholder="$t('printTemplates.dialog.defaultTargetPlaceholder')"
                :loading="targetsLoading"
                style="width: 100%"
                filterable
                clearable
              >
                <el-option
                  v-for="opt in targetOptions"
                  :key="opt.value"
                  :label="opt.name"
                  :value="opt.value"
                />
              </el-select>
            </el-form-item>
          </el-col>
        </el-row>
        <el-form-item :label="$t('printTemplates.dialog.description')" prop="description">
          <el-input
            v-model="form.description"
            type="textarea"
            :rows="2"
            :placeholder="$t('printTemplates.dialog.descriptionPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('printTemplates.dialog.content')" prop="content">
          <el-input
            v-model="form.content"
            type="textarea"
            :rows="10"
            :placeholder="$t('printTemplates.dialog.contentPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('printTemplates.dialog.cssStyles')" prop="css_styles">
          <el-input
            v-model="form.css_styles"
            type="textarea"
            :rows="4"
            :placeholder="$t('printTemplates.dialog.cssStylesPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="$t('printTemplates.dialog.variables')">
          <div class="variable-editor">
            <div class="variable-toolbar">
              <el-button size="small" @click="addVariableRow">{{
                $t('printTemplates.dialog.variableAddRow')
              }}</el-button>
              <el-button size="small" @click="copyVariableRow">{{
                $t('printTemplates.dialog.variableCopyRow')
              }}</el-button>
              <span class="variable-hint">{{ $t('printTemplates.dialog.variablePasteHint') }}</span>
            </div>
            <el-table
              :data="variableRows"
              border
              size="small"
              :aria-label="$t('printTemplates.dialog.variableAria')"
            >
              <el-table-column type="index" label="#" width="48" align="center" />
              <el-table-column :label="$t('printTemplates.dialog.variableKey')" min-width="140">
                <template #default="{ row }">
                  <el-input
                    v-model="row.key"
                    :class="{ 'is-invalid': row.errors.key }"
                    @input="row.errors.key = ''"
                  />
                  <div v-if="row.errors.key" class="variable-row-error">
                    {{ row.errors.key }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column :label="$t('printTemplates.dialog.variableValue')" min-width="160">
                <template #default="{ row }">
                  <el-input
                    v-model="row.value"
                    :class="{ 'is-invalid': row.errors.value }"
                    @input="row.errors.value = ''"
                  />
                  <div v-if="row.errors.value" class="variable-row-error">
                    {{ row.errors.value }}
                  </div>
                </template>
              </el-table-column>
              <el-table-column
                :label="$t('printTemplates.dialog.variableOperation')"
                width="76"
                align="center"
              >
                <template #default="{ $index }">
                  <el-button link type="danger" size="small" @click="removeVariableRow($index)">
                    {{ $t('printTemplates.dialog.variableDeleteRow') }}
                  </el-button>
                </template>
              </el-table-column>
            </el-table>
            <div v-if="variableGeneralError" class="variable-row-error">
              {{ variableGeneralError }}
            </div>
          </div>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="dialogVisible = false">{{
          $t('printTemplates.dialog.cancel')
        }}</el-button>
        <el-button type="primary" :loading="submitLoading" @click="handleSubmit">{{
          $t('printTemplates.dialog.confirm')
        }}</el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-model="previewVisible"
      :title="$t('printTemplates.previewDialog.title')"
      :width="isPhone ? '95%' : '900px'"
      :aria-label="$t('printTemplates.previewDialog.ariaLabel')"
    >
      <div v-loading="previewLoading" class="preview-container">
        <!-- Wave B-2 修复（B3-2）：使用 DOMPurify 净化后端返回的 HTML，防止 XSS 注入 -->
        <!-- eslint-disable-next-line vue/no-v-html -- 安全：已通过 DOMPurify 净化 -->
        <div v-if="previewData" v-html="sanitizedPreview"></div>
        <div v-else class="no-preview">{{ $t('printTemplates.previewDialog.noData') }}</div>
      </div>
      <template #footer>
        <el-button @click="previewVisible = false">{{
          $t('printTemplates.previewDialog.close')
        }}</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<script setup lang="ts">
import { isGlobalErrorShown } from '@/api/global-error-mark';
import { isDialogDismissal } from '@/utils/monitor';
import NumericInput from '@/components/NumericInput.vue';
import { ref, reactive, computed, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { ElMessage, ElMessageBox, type FormInstance, type FormRules } from 'element-plus';
import { Plus, Search } from '@element-plus/icons-vue';
// Wave B-2 修复（B3-2）：引入 DOMPurify 用于净化后端返回的 HTML 模板，防止 XSS
import DOMPurify from 'dompurify';
import {
  createPrintTemplate,
  updatePrintTemplate,
  deletePrintTemplate,
  previewPrintTemplate,
  setDefaultPrintTemplate,
  copyPrintTemplate,
  type PrintTemplate,
  type CreatePrintTemplateRequest,
  type UpdatePrintTemplateRequest,
} from '@/api/print-templates';
import { getPrintTargetList } from '@/api/print-targets';
import { PERMISSIONS } from '@/constants/permissions';
// ：接入 useTableApi，消除手写 list/total/listLoading/fetchData 重复
import { useTableApi } from '@/composables/useTableApi';
import { logAuxLoadFailure } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

// ：useTableApi 自动管理分页状态、数据加载，自动 watch page/pageSize 变化触发重载
// getPrintTemplateList 返回 ApiResponse<PrintTemplate[]>（{ data: T[], total: number }），
// useTableApi detectList 会 fallback 到 obj.data 取裸数组，detectTotal 取外层 total
const {
  data: list,
  loading,
  total,
  page,
  pageSize,
  refresh: fetchData,
  setQueryParam,
} = useTableApi<PrintTemplate>({
  url: '/print-templates',
  onError: (err: unknown) => {
    //  P2-D 修复（v5 复审）：unknown + 类型守卫
    if (!isGlobalErrorShown(err)) {
      ElMessage.error(
        (err instanceof Error ? err.message : String(err)) || t('printTemplates.message.loadFailed')
      );
    }
  },
});

// ：listQuery 仅保留筛选字段用于表单 v-model 绑定，分页字段由 useTableApi 管理
const listQuery = reactive({
  keyword: '',
  module: '',
  type: '',
  status: '',
});

// D05 ：moduleMap/typeMap 改为函数返回，使 t() 在每次渲染时响应式求值（参照 AssetListTab.vue 的 getCategoryLabel）
const getModuleLabel = (module: string) => {
  const map: Record<string, string> = {
    sales: t('printTemplates.module.sales'),
    purchase: t('printTemplates.module.purchase'),
    inventory: t('printTemplates.module.inventory'),
    finance: t('printTemplates.module.finance'),
    production: t('printTemplates.module.production'),
    logistics: t('printTemplates.module.logistics'),
  };
  return map[module] || module;
};

const getTypeLabel = (type: string) => {
  const map: Record<string, string> = {
    order: t('printTemplates.type.order'),
    invoice: t('printTemplates.type.invoice'),
    receipt: t('printTemplates.type.receipt'),
    label: t('printTemplates.type.label'),
    report: t('printTemplates.type.report'),
    custom: t('printTemplates.type.custom'),
  };
  return map[type] || type;
};

/**
 * 单据类型候选：由现有模板行的 doc_type 去重派生（渲染链路支持的类型集与内置模板种子一一对应，
 * 由后端集成测试 print_doc_type_catalog_consistency_test 锁定）。
 * 显示名沿用该 doc_type 现有模板的中文名，词表外值原样显示并交由后端 400 点名，不在前端造名。
 */
const docTypeOptions = computed(() => {
  const byValue = new Map<string, string>();
  for (const row of list.value) {
    if (row.doc_type && !byValue.has(row.doc_type)) {
      byValue.set(row.doc_type, row.template_name || row.doc_type);
    }
  }
  return [...byValue.entries()].map(([value, name]) => ({ value, name }));
});

/** 列表/表单显示的单据类型名：候选由模板行自身派生，故每个 row.doc_type 必能在表内命中 */
const getDocTypeLabel = (docType: string) =>
  docTypeOptions.value.find(item => item.value === docType)?.name ?? docType;

/** 打印目标候选（启用中的行）：模板可绑定缺省目标，未绑定的模板发起打印时需现场选择目标 */
const targetOptions = ref<{ value: string; name: string }[]>([]);
const targetsLoading = ref(false);

const loadTargets = async () => {
  targetsLoading.value = true;
  try {
    const res = await getPrintTargetList();
    targetOptions.value = res.data
      .filter(target => target.enabled)
      .map(target => ({ value: target.target_code, name: target.display_name }));
  } catch (error: unknown) {
    logAuxLoadFailure('获取打印目标列表失败:', error);
    targetOptions.value = [];
  } finally {
    targetsLoading.value = false;
  }
};

const dialogVisible = ref(false);
onMounted(loadTargets);
const formRef = ref<FormInstance>();
const submitLoading = ref(false);

/** 变量配置改为键值表格，提交时按行组装为后端 Record<string, unknown> */
interface VariableRow {
  key: string;
  value: string;
  errors: { key?: string; value?: string };
}

const createVariableRow = (): VariableRow => ({ key: '', value: '', errors: {} });

const variableRows = ref<VariableRow[]>([createVariableRow()]);
const variableGeneralError = ref('');

const syncVariableRowsFromValue = (value: unknown) => {
  variableGeneralError.value = '';
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    variableRows.value = [createVariableRow()];
    return;
  }
  const entries = Object.entries(value as Record<string, unknown>);
  variableRows.value = entries.length
    ? entries.map(([key, val]) => ({
        key,
        value: val === null || val === undefined ? '' : String(val),
        errors: {},
      }))
    : [createVariableRow()];
};

const addVariableRow = () => {
  variableGeneralError.value = '';
  variableRows.value = [...variableRows.value, createVariableRow()];
};

const copyVariableRow = () => {
  variableGeneralError.value = '';
  const last = variableRows.value[variableRows.value.length - 1] ?? createVariableRow();
  variableRows.value = [...variableRows.value, { key: last.key, value: last.value, errors: {} }];
};

const removeVariableRow = (index: number) => {
  variableGeneralError.value = '';
  const next = variableRows.value.filter((_, i) => i !== index);
  variableRows.value = next.length ? next : [createVariableRow()];
};

const validateVariableRows = (): boolean => {
  variableGeneralError.value = '';
  const keys = new Set<string>();
  let valid = true;
  variableRows.value.forEach((row, index) => {
    row.errors = {};
    const key = row.key.trim();
    if (!key) {
      row.errors.key = t('printTemplates.dialog.variableRowRequired', {
        row: index + 1,
        message: t('printTemplates.dialog.variableKeyRequired'),
      });
      valid = false;
    } else if (keys.has(key)) {
      row.errors.key = t('printTemplates.dialog.variableRowRequired', {
        row: index + 1,
        message: t('printTemplates.dialog.variableKeyDuplicate'),
      });
      valid = false;
    } else {
      keys.add(key);
    }
    if (row.value === '') {
      row.errors.value = t('printTemplates.dialog.variableRowRequired', {
        row: index + 1,
        message: t('printTemplates.dialog.variableValueRequired'),
      });
      valid = false;
    }
  });
  if (!variableRows.value.length) {
    variableGeneralError.value = t('printTemplates.dialog.variableAtLeastOneRow');
    return false;
  }
  return valid;
};

const buildVariables = (): Record<string, unknown> =>
  Object.fromEntries(variableRows.value.map(row => [row.key.trim(), row.value]));

const form = reactive<Partial<PrintTemplate>>({
  id: undefined,
  template_code: '',
  template_name: '',
  description: '',
  module: 'sales',
  type: 'order',
  doc_type: '',
  paper_size: 'A4',
  orientation: 'portrait',
  copies_default: 1,
  default_target_name: null,
  content: '',
  css_styles: '',
  variables: {},
  status: 'active',
  is_default: false,
});

const rules: FormRules = {
  template_code: [
    {
      required: true,
      message: t('printTemplates.validation.templateCodeRequired'),
      trigger: 'blur',
    },
  ],
  template_name: [
    {
      required: true,
      message: t('printTemplates.validation.templateNameRequired'),
      trigger: 'blur',
    },
  ],
  module: [
    { required: true, message: t('printTemplates.validation.moduleRequired'), trigger: 'change' },
  ],
  type: [
    { required: true, message: t('printTemplates.validation.typeRequired'), trigger: 'change' },
  ],
  doc_type: [
    {
      required: true,
      message: t('printTemplates.validation.docTypeRequired'),
      trigger: 'change',
    },
  ],
  paper_size: [
    {
      required: true,
      message: t('printTemplates.validation.paperSizeRequired'),
      trigger: 'change',
    },
  ],
  orientation: [
    {
      required: true,
      message: t('printTemplates.validation.orientationRequired'),
      trigger: 'change',
    },
  ],
  content: [
    { required: true, message: t('printTemplates.validation.contentRequired'), trigger: 'blur' },
  ],
};

const openDialog = (row?: PrintTemplate) => {
  if (row) {
    Object.assign(form, row);
    syncVariableRowsFromValue(row.variables);
  } else {
    Object.assign(form, {
      id: undefined,
      template_code: '',
      template_name: '',
      description: '',
      module: 'sales',
      type: 'order',
      doc_type: '',
      paper_size: 'A4',
      orientation: 'portrait',
      copies_default: 1,
      default_target_name: null,
      content: '',
      css_styles: '',
      variables: {},
      status: 'active',
      is_default: false,
    });
    syncVariableRowsFromValue(null);
  }
  dialogVisible.value = true;
};

const handleSubmit = async () => {
  if (!formRef.value) return;
  await formRef.value.validate(async valid => {
    if (!valid) return;

    submitLoading.value = true;
    try {
      if (!validateVariableRows()) return;
      form.variables = buildVariables();
      if (form.id) {
        // 载荷按后端 UpdatePrintTemplateRequest 键集显式构造：
        // id/created_by/created_by_name/created_at/updated_at 非 DTO 字段（整表单直传=被静默丢弃的假提交）；
        // template_name 带 length(min=1) 校验，空串省略该键（发送 "" 直接 422）。
        const payload: UpdatePrintTemplateRequest = {
          template_code: form.template_code,
          module: form.module,
          type: form.type,
          doc_type: form.doc_type,
          paper_size: form.paper_size,
          orientation: form.orientation,
          copies_default: form.copies_default,
          // 可空列三态：选择器清空即显式 null（后端据此清空缺省目标），不发空串
          default_target_name: form.default_target_name || null,
          content: form.content,
          css_styles: form.css_styles,
          variables: form.variables,
          is_default: form.is_default,
          status: form.status,
        };
        if (form.template_name) payload.template_name = form.template_name;
        if (form.description) payload.description = form.description;
        await updatePrintTemplate(form.id, payload);
      } else {
        // CreatePrintTemplateRequest：template_name 必填非 Option（表单 rules 已保证非空）
        const payload: CreatePrintTemplateRequest = {
          template_name: form.template_name ?? '',
          doc_type: form.doc_type ?? '',
          template_code: form.template_code,
          module: form.module,
          type: form.type,
          paper_size: form.paper_size,
          orientation: form.orientation,
          copies_default: form.copies_default,
          content: form.content,
          css_styles: form.css_styles,
          variables: form.variables,
          is_default: form.is_default,
          status: form.status,
        };
        // Option<String> 描述空值省略该键，不落库空串（范式同 用户管理页）
        if (form.description) payload.description = form.description;
        // 缺省打印目标只在真配置时发送键（空串会被后端归一为未配置，但键应缺席而非空值）
        if (form.default_target_name) payload.default_target_name = form.default_target_name;
        await createPrintTemplate(payload);
      }
      ElMessage.success(t('printTemplates.message.operationSuccess'));
      dialogVisible.value = false;
      fetchData();
    } catch (error: unknown) {
      //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('printTemplates.message.operationFailed')
        );
      }
    } finally {
      submitLoading.value = false;
    }
  });
};

const handleDelete = async (row: PrintTemplate) => {
  try {
    await ElMessageBox.confirm(
      t('printTemplates.message.deleteConfirm'),
      t('printTemplates.message.deleteConfirmTitle'),
      {
        type: 'warning',
        confirmButtonText: t('common.confirm'),
        cancelButtonText: t('common.cancel'),
      }
    );
    await deletePrintTemplate(row.id);
    ElMessage.success(t('printTemplates.message.deleteSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('printTemplates.message.deleteFailed')
        );
      }
  }
};

const previewVisible = ref(false);
const previewLoading = ref(false);
const previewData = ref('');
const currentPreviewTemplate = ref<PrintTemplate | null>(null);

// Wave B-2 修复（B3-2）：使用 DOMPurify.sanitize 净化预览 HTML 内容
// 安全原因：v-html 默认不转义，后端返回的打印模板内容若包含恶意脚本（<script>、onerror 等），
// 会在浏览器中执行导致 XSS 攻击。DOMPurify 通过白名单过滤危险标签和属性。
const sanitizedPreview = computed(() => {
  if (!previewData.value) return '';
  return DOMPurify.sanitize(previewData.value, {
    USE_PROFILES: { html: true },
    // 禁止危险标签（脚本/iframe/object/embed），即使 DOMPurify 默认也会过滤，作为双保险
    FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form'],
    FORBID_ATTR: ['onerror', 'onload', 'onclick', 'onmouseover'],
  });
});

/**
 * 模板管理页预览的示例变量（用户 2026-12-31 口径）：
 * 模板管理页用示例数据填充变量看版式；订单等真实单据预览/打印必须用真实单据数据。
 * 取值规则：模板自身 variables 里已定义的值优先；否则按正文里出现的 {{变量}} 占位符
 * 逐个生成可读示例值（字段名 → 中文/示例文本），保证预览不出现原始 {{...}}。
 */
const buildSampleVariables = (row: PrintTemplate): Record<string, string> => {
  const result: Record<string, string> = {};
  const own = row.variables ?? {};
  for (const [key, value] of Object.entries(own)) {
    result[key] = typeof value === 'string' ? value : JSON.stringify(value);
  }
  const content = row.content ?? '';
  const placeholderPattern = /\{\{\s*([\w.]+)\s*\}\}/g;
  let match: RegExpExecArray | null;
  while ((match = placeholderPattern.exec(content)) !== null) {
    const key = match[1];
    if (key && !(key in result)) {
      result[key] = `示例${key}`;
    }
  }
  return result;
};

const handlePreview = async (row: PrintTemplate) => {
  previewLoading.value = true;
  previewVisible.value = true;
  currentPreviewTemplate.value = row;
  try {
    // 模板管理页无单据上下文：用示例数据填充变量看版式（真实单据预览走业务单据侧真实数据）
    const res = await previewPrintTemplate(row.id, buildSampleVariables(row));
    // P2-16 修复回归（）：res.data 是 PrintTemplatePreviewResult，取 html 字段
    previewData.value = res.data?.html || '';
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('printTemplates.message.previewFailed')
      );
    }
    previewData.value = '';
  } finally {
    previewLoading.value = false;
  }
};

const handleSetDefault = async (row: PrintTemplate) => {
  try {
    await ElMessageBox.confirm(
      t('printTemplates.message.setDefaultConfirm'),
      t('printTemplates.message.setDefaultConfirmTitle'),
      {
        type: 'warning',
        confirmButtonText: t('common.confirm'),
        cancelButtonText: t('common.cancel'),
      }
    );
    await setDefaultPrintTemplate(row.id);
    ElMessage.success(t('printTemplates.message.setDefaultSuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isDialogDismissal(error))
      if (!isGlobalErrorShown(error)) {
        ElMessage.error(
          (error instanceof Error ? error.message : String(error)) ||
            t('printTemplates.message.setDefaultFailed')
        );
      }
  }
};

const handleCopy = async (row: PrintTemplate) => {
  try {
    await copyPrintTemplate(row.id);
    ElMessage.success(t('printTemplates.message.copySuccess'));
    fetchData();
  } catch (error: unknown) {
    //  P2-D 修复（v5 复审）：原 catch (error: any) 改为 unknown + 类型守卫
    if (!isGlobalErrorShown(error)) {
      ElMessage.error(
        (error instanceof Error ? error.message : String(error)) ||
          t('printTemplates.message.copyFailed')
      );
    }
  }
};

// ：同步筛选条件到 useTableApi.queryParams，再触发刷新
const syncQueryParams = () => {
  setQueryParam('keyword', listQuery.keyword || undefined);
  setQueryParam('module', listQuery.module || undefined);
  setQueryParam('type', listQuery.type || undefined);
  setQueryParam('status', listQuery.status || undefined);
};

// ：搜索前先同步筛选条件，重置到首页再加载
const handleSearch = () => {
  syncQueryParams();
  page.value = 1;
  fetchData();
};

// ：分页（useTableApi 自动 watch page/pageSize 变化触发重载）
const handlePageChange = (p: number) => {
  page.value = p;
};

const handleSizeChange = (s: number) => {
  pageSize.value = s;
  page.value = 1;
};

// ：useTableApi 构造时自动初始加载，无需 onMounted 调用 fetchData
</script>

<style scoped>
.print-templates-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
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
.filter-container {
  display: flex;
  gap: 12px;
  margin-bottom: 16px;
}
.pagination-container {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
}
.preview-container {
  min-width: 0;
  min-height: 300px;
  max-height: 560px;
  overflow: auto;
  border: 1px solid var(--bx-border-lighter);
  border-radius: 4px;
  padding: 16px;
}
.no-preview {
  text-align: center;
  color: var(--bx-text-secondary);
  padding: 40px;
}
.variable-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.variable-hint {
  font-size: 12px;
  color: var(--el-text-color-secondary);
}
.variable-row-error {
  font-size: 12px;
  color: var(--el-color-danger);
  margin-top: 2px;
}
.variable-editor :deep(.el-input.is-invalid .el-input__wrapper) {
  box-shadow: 0 0 0 1px var(--el-color-danger) inset;
}

@media (max-width: 767px) {
  .print-templates-page {
    padding: 12px;
  }
}
</style>
