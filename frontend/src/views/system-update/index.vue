<!--
  system-update/index.vue - 系统更新管理（拆分重构版）
  任务编号: P14 批 2 I-3 
  拆分：725 行 → 精简 + 子组件 + 2 composable + 1 工具
  版本 tab 随「无真实版本列表端点」移除；任务/备份 tab 走真实 PaginatedResponse 端点
-->
<template>
  <div class="system-update-page">
    <div class="page-header">
      <h2 class="page-title">{{ t('systemUpdate.index.title') }}</h2>
      <div class="header-actions">
        <el-button
          v-permission="PERMISSIONS.SYSTEM_UPDATE_CHECK_READ"
          type="primary"
          :loading="upd.isChecking"
          @click="upd.handleCheckUpdate"
        >
          <el-icon><Refresh /></el-icon>
          {{ t('systemUpdate.index.buttonCheckUpdate') }}
        </el-button>
        <el-button
          v-permission="PERMISSIONS.SYSTEM_UPDATE_BACKUPS_CREATE"
          @click="onOpenBackupDialog"
        >
          <el-icon><FolderAdd /></el-icon>
          {{ t('systemUpdate.index.buttonCreateBackup') }}
        </el-button>
      </div>
    </div>

    <SystemUpdateInfoCards
      :current-version="upd.currentVersion"
      :latest-version="upd.latestVersion"
      :has-update="upd.hasUpdate"
      :is-updating="upd.isUpdating"
      :apply-message="upd.applyMessage"
      :applied-version="upd.appliedVersion"
      :restart-pending="upd.restartPending"
      :format-file-size="formatFileSize"
      @trigger-update="upd.triggerUpdate"
    />

    <el-tabs v-model="activeTab">
      <el-tab-pane :label="t('systemUpdate.index.tabTasks')" name="tasks">
        <SystemUpdateTaskTab
          v-model:page="upd.taskPage"
          v-model:page-size="upd.taskPageSize"
          :tasks="upd.tasks"
          :loading="upd.taskLoading"
          :load-failed="upd.taskLoadFailed"
          :total="upd.taskTotal"
          :task-status-type-map="taskStatusTypeMap"
          @rollback="proc.handleRollback"
          @cancel="proc.handleCancelTask"
          @view-detail="upd.viewTaskDetail"
          @retry="upd.fetchTasks"
        />
      </el-tab-pane>

      <el-tab-pane :label="t('systemUpdate.index.tabBackups')" name="backups">
        <SystemUpdateBackupTab
          v-model:page="upd.backupPage"
          v-model:page-size="upd.backupPageSize"
          :backups="upd.backups"
          :loading="upd.backupLoading"
          :load-failed="upd.backupLoadFailed"
          :total="upd.backupTotal"
          :backup-status-type-map="backupStatusTypeMap"
          :format-file-size="formatFileSize"
          @view-detail="upd.viewBackupDetail"
          @retry="upd.fetchBackups"
        />
      </el-tab-pane>
    </el-tabs>

    <!-- 备份详情（getSystemBackup 回源） -->
    <el-dialog
      v-model="backupDetailVisible"
      :title="t('systemUpdate.backupTab.buttonDetail')"
      :width="isPhone ? '95%' : '520px'"
    >
      <el-descriptions v-if="upd.currentBackupDetail" :column="2" border>
        <el-descriptions-item :label="t('systemUpdate.detail.id')">{{
          upd.currentBackupDetail.id
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.backupCode')">{{
          upd.currentBackupDetail.backup_code
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.status')">{{
          upd.currentBackupDetail.status
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.fileSize')">{{
          formatFileSize(upd.currentBackupDetail.file_size)
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.createdAt')" :span="2">{{
          upd.currentBackupDetail.created_at
        }}</el-descriptions-item>
      </el-descriptions>
    </el-dialog>

    <!-- 任务详情（getUpdateTask 回源）。后端进度值无中间态，故详情不展示误导性百分比，仅显状态 -->
    <el-dialog
      v-model="taskDetailVisible"
      :title="t('systemUpdate.taskTab.buttonDetail')"
      :width="isPhone ? '95%' : '520px'"
    >
      <el-descriptions v-if="upd.currentTaskDetail" :column="2" border>
        <el-descriptions-item :label="t('systemUpdate.detail.id')">{{
          upd.currentTaskDetail.id
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.taskType')">{{
          upd.currentTaskDetail.task_type
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.status')">{{
          upd.currentTaskDetail.status
        }}</el-descriptions-item>
        <el-descriptions-item :label="t('systemUpdate.detail.createdAt')" :span="2">{{
          upd.currentTaskDetail.created_at
        }}</el-descriptions-item>
      </el-descriptions>
    </el-dialog>

    <SystemUpdateBackupForm
      v-model:visible="backupDialogVisible"
      :form="upd.backupForm"
      :submit-loading="upd.backupSubmitLoading"
      @update:form="v => Object.assign(upd.backupForm, v)"
      @submit="onBackupSubmit"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, onMounted } from 'vue';
import { useBreakpoint } from '@/composables/useBreakpoint';
import { useI18n } from 'vue-i18n';
import { Refresh, FolderAdd } from '@element-plus/icons-vue';
import { PERMISSIONS } from '@/constants/permissions';
import { useSysUpd } from './composables/useSysUpd';
import { useSysUpdProc } from './composables/useSysUpdProc';
import * as sysUpdFmts from './composables/sysUpdFmts';
import SystemUpdateTaskTab from './tabs/SystemUpdateTaskTab.vue';
import SystemUpdateBackupTab from './tabs/SystemUpdateBackupTab.vue';
import SystemUpdateInfoCards from './components/SystemUpdateInfoCards.vue';
import SystemUpdateBackupForm from './components/SystemUpdateBackupForm.vue';

const { t } = useI18n({ useScope: 'global' });
const { width } = useBreakpoint();
const isPhone = computed(() => width.value < 768);

const activeTab = ref('tasks');

// useSysUpd 返回 reactive 包装，通过 upd.xxx 访问
const upd = useSysUpd();

// 备份/任务详情对话框可见性（内容来自 useSysUpd 的 currentBackupDetail/currentTaskDetail）
const backupDetailVisible = ref(false);
const taskDetailVisible = ref(false);
watch(
  () => [upd.currentBackupDetail, upd.currentTaskDetail] as const,
  ([b, task]) => {
    if (b) backupDetailVisible.value = true;
    if (task) taskDetailVisible.value = true;
  }
);

// 流程性方法（回滚/取消；备份删除/恢复/下载后端端点不存在，按钮已置灰，不挂死调用）
const proc = useSysUpdProc({
  fetchTasks: upd.fetchTasks,
});

// 状态类型映射（el-tag type，非文本，不需 i18n）+ 文件大小格式化（来自 sysUpdFmts 工具）
const { TASK_STATUS_TYPE, BACKUP_STATUS_TYPE, formatFileSize } = sysUpdFmts;

// 模板里用 statusTypeMap 短名（与子组件 props 名称对齐）
const taskStatusTypeMap = TASK_STATUS_TYPE;
const backupStatusTypeMap = BACKUP_STATUS_TYPE;

// 对话框可见性本地 ref
const backupDialogVisible = ref(false);

/** 打开创建备份对话框 */
const onOpenBackupDialog = () => {
  upd.resetBackupForm();
  backupDialogVisible.value = true;
};

/** 提交备份表单 */
const onBackupSubmit = async () => {
  const ok = await upd.handleBackupSubmit();
  if (ok) backupDialogVisible.value = false;
};

// 移除 useTableApi 自动加载的 3 个 fetch 中的版本 fetch；保留 fetchCurrentVersion
onMounted(() => {
  upd.fetchCurrentVersion();
});
</script>

<style scoped>
.system-update-page {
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
</style>
