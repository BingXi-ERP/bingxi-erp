<!--
  data-import/index.vue - 数据导入管理（拆分重构版）
  任务编号: P14 批 2 I-3 
  拆分：596 行 → ~120 行 + 4 子组件 + 2 composable + 1 工具
  ：适配 useTableApi（v-model:page/page-size, queryParams, 移除 onMounted fetch）
  行为完全保持一致（仅结构重构）
-->
<template>
  <div class="data-import-page">
    <div class="page-header">
      <h2 class="page-title">{{ t('dataImport.page.title') }}</h2>
      <div class="header-actions">
        <el-button type="primary" @click="diProc.openTemplateDialog()">
          <el-icon><Plus /></el-icon>
          {{ t('dataImport.page.newTemplate') }}
        </el-button>
      </div>
    </div>

    <el-tabs v-model="di.activeTab">
      <el-tab-pane :label="t('dataImport.page.templatesTab')" name="templates">
        <DataImportTemplateTable
          v-model:page="di.templatePage"
          v-model:page-size="di.templatePageSize"
          :data="di.templates"
          :loading="di.templateLoading"
          :total="di.templateTotal"
          :query-params="di.templateQueryParams"
          @fetch="di.handleTemplateSearch"
          @update:query-params="v => Object.assign(di.templateQueryParams, v)"
          @edit="diProc.openTemplateDialog"
          @delete="diProc.handleDeleteTemplate"
          @download="diProc.handleDownloadTemplate"
          @upload="diProc.openUploadDialog"
        />
      </el-tab-pane>

      <el-tab-pane :label="t('dataImport.page.tasksTab')" name="tasks">
        <DataImportTaskTable
          v-model:page="di.taskPage"
          v-model:page-size="di.taskPageSize"
          :data="di.tasks"
          :loading="di.taskLoading"
          :total="di.taskTotal"
          :query-params="di.taskQueryParams"
          @fetch="di.handleTaskSearch"
          @update:query-params="v => Object.assign(di.taskQueryParams, v)"
          @retry="diProc.handleRetryTask"
          @cancel="diProc.handleCancelTask"
          @download-log="diProc.handleDownloadErrorLog"
        />
      </el-tab-pane>
    </el-tabs>

    <DataImportTemplateForm
      ref="diProcTemplateForm"
      v-model:visible="diProc.templateDialogVisible"
      :form="diProc.templateForm"
      :rules="diProc.templateRules"
      :submit-loading="diProc.templateSubmitLoading"
      @update:form="(v: DataImportTemplateFormData) => Object.assign(diProc.templateForm, v)"
      @submit="diProc.handleTemplateSubmit"
    />

    <DataImportTemplateUpload
      v-model:visible="diProc.uploadDialogVisible"
      :loading="diProc.uploadLoading"
      @submit="diProc.handleUpload"
      @exceed="diProc.handleExceed"
      @file-change="diProc.handleFileChange"
    />
  </div>
</template>

<script setup lang="ts">
import { Plus } from '@element-plus/icons-vue';
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useDi } from './composables/useDi';
import { useDiProc, type DataImportTemplateFormData } from './composables/useDiProc';
import DataImportTemplateTable from './components/DataImportTemplateTable.vue';
import DataImportTaskTable from './components/DataImportTaskTable.vue';
import DataImportTemplateForm from './components/DataImportTemplateForm.vue';
import DataImportTemplateUpload from './components/DataImportTemplateUpload.vue';

const { t } = useI18n({ useScope: 'global' });

// 业务状态
const di = useDi();
const diProcTemplateForm = ref<InstanceType<typeof DataImportTemplateForm> | null>(null);
const diProc = useDiProc({
  fetchTemplates: di.fetchTemplates,
  fetchTasks: di.fetchTasks,
  activeTab: di.activeTab,
  templateFormRef: diProcTemplateForm,
});

// 列表由 useTableApi setup 自动加载，无需 onMounted 调用 fetch
</script>

<style scoped>
.data-import-page {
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
.header-actions {
  display: flex;
  align-items: center;
}

@media (max-width: 767px) {
  .data-import-page {
    padding: 12px;
  }
}
</style>
