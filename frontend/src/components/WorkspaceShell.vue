<template>
  <section class="workspace-shell" :aria-label="workspace ? t(workspace.titleKey) : undefined">
    <el-result
      v-if="!workspace"
      icon="error"
      :title="t('workspace.errors.notFoundTitle')"
      :sub-title="t('workspace.errors.notFoundSubtitle')"
    >
      <template #extra>
        <el-button type="primary" @click="router.push('/dashboard')">
          {{ t('workspace.actions.backDashboard') }}
        </el-button>
      </template>
    </el-result>

    <el-result
      v-else-if="!activeTab"
      icon="warning"
      :title="t('workspace.errors.forbiddenTitle')"
      :sub-title="t('workspace.errors.forbiddenSubtitle')"
    />
    <el-tabs v-else v-model="activeTabKey" class="workspace-tabs" lazy>
      <el-tab-pane
        v-for="tab in visibleTabs"
        :key="tab.key"
        :label="t(tab.labelKey)"
        :name="tab.key"
      >
        <component :is="tab.component" />
      </el-tab-pane>
    </el-tabs>
  </section>
</template>

<script setup lang="ts">
import { useRouter } from 'vue-router';
import { useI18n } from 'vue-i18n';
import { useWorkspaceTabs } from '@/composables/useWorkspaceTabs';

const router = useRouter();
const { t } = useI18n({ useScope: 'global' });
const { workspace, visibleTabs, activeTab, activeTabKey } = useWorkspaceTabs();
</script>

<style scoped>
.workspace-shell {
  min-width: 0;
}

.workspace-tabs {
  width: 100%;
}
</style>
