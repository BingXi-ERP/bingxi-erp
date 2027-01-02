<!--
  WorkspaceTabLoading.vue - 工作台懒加载页签骨架
  页签 chunk 在途时由 defineAsyncComponent 挂载，消除切页签的纯白闪烁。
-->
<template>
  <div class="workspace-tab-loading" role="status" :aria-label="t('workspace.loading.ariaLabel')">
    <el-skeleton :rows="6" animated />
  </div>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n';

const { t } = useI18n({ useScope: 'global' });
</script>

<style scoped>
.workspace-tab-loading {
  padding: 16px;
}
</style>
