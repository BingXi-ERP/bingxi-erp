<template>
  <view class="page form-page">
    <view v-if="$slots.notice" class="form-page__notice">
      <slot name="notice" />
    </view>
    <view class="form-page__content">
      <slot />
    </view>
    <view v-if="$slots.footer" class="form-page__footer">
      <slot name="footer" />
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 表单页模板：校验提示在表单上方，表单分组在内容区滚动，提交与取消固定在底部操作区。
 * 提示区与操作区不传插槽就不渲染，避免只有表单项却留空白提示条与底栏。
 */
</script>

<style scoped>
.form-page {
  display: flex;
  flex-direction: column;
  padding-bottom: 0;
}

.form-page__content {
  flex: 1;
}

.form-page__notice {
  background: var(--color-danger);
  border-radius: var(--radius-sm);
  color: var(--color-surface);
  margin-bottom: var(--space-3);
  padding: var(--space-2) var(--space-3);
}

.form-page__footer {
  background: var(--color-surface);
  border-top: var(--hairline) solid var(--color-border);
  display: flex;
  justify-content: space-between;
  padding: var(--space-2) var(--space-3);
}
</style>
