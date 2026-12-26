<!--
  fixed-assets/index.vue - 固定资产主入口（容器组件）
  ----------------------------------------------------------------
  拆分说明（2026-06-15 B3-2）：
  原 NNN 行"上帝组件"已拆分为以下独立子组件，
  位于 views/fixed-assets/tabs/ 目录：

  | Tab       | 子组件                              |
  | --------- | ----------------------------------- |
  | 固定资产  | tabs/AssetListTab.vue               |

  本主入口仅承担：容器与公共样式。
-->
<template>
  <div class="fixed-assets-page" :aria-label="t('fixedAssets.index.pageAriaLabel')">
    <AssetListTab />
  </div>
</template>

<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import AssetListTab from './tabs/AssetListTab.vue';

const { t } = useI18n({ useScope: 'global' });
</script>

<style scoped>
.fixed-assets-page {
  padding: 24px;
  background-color: var(--bx-bg-subtle);
  min-height: 100%;
}
:deep(.page-header) {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}
:deep(.page-title) {
  margin: 0;
  font-size: 20px;
  font-weight: 600;
  color: var(--bx-text-primary);
}
:deep(.filter-card) {
  margin-bottom: 20px;
}
:deep(.summary-row) {
  margin-bottom: 20px;
}
:deep(.summary-card) {
  border-radius: 12px;
}
:deep(.summary-label) {
  font-size: 14px;
  color: var(--bx-text-secondary);
  margin-bottom: 8px;
}
:deep(.summary-value) {
  font-size: 28px;
  font-weight: 700;
  color: var(--bx-text-primary);
  line-height: 1.2;
}
:deep(.pagination-wrapper) {
  margin-top: 16px;
  display: flex;
  justify-content: flex-end;
}
:deep(.text-red) {
  color: var(--bx-color-danger);
}

@media (max-width: 767px) {
  .fixed-assets-page {
    padding: 12px;
  }
}
</style>
