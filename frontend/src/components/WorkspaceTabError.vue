<!--
  WorkspaceTabError.vue - 工作台懒加载页签失败态
  页签 chunk 加载失败（多为发版后旧资源被删）时由 defineAsyncComponent 挂载。
  重试走整页刷新：动态 import 命中的仍是旧 index.html 的失效清单，只有刷新才能拉取新清单。
-->
<template>
  <el-result
    icon="error"
    :title="t('workspace.errors.loadFailedTitle')"
    :sub-title="t('workspace.errors.loadFailedSubtitle')"
  >
    <template #extra>
      <el-button type="primary" @click="reload">
        {{ t('workspace.actions.retry') }}
      </el-button>
    </template>
  </el-result>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { logger } from '@/utils/logger';

const { t } = useI18n({ useScope: 'global' });

function reload(): void {
  logger.warn('工作台页签资源加载失败，用户触发整页刷新重试');
  window.location.reload();
}
</script>
