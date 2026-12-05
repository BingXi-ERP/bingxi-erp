<template>
  <view class="field-group" data-test="field-group">
    <view class="field-group__label">
      <text>{{ t(labelKey) }}</text>
      <text v-if="required" class="field-group__required" data-test="required">
        {{ t('fieldGroup.required') }}
      </text>
    </view>
    <slot />
    <view v-if="errorKey" class="field-group__error" data-test="error">{{ t(errorKey) }}</view>
  </view>
</template>

<script setup lang="ts">
/**
 * 表单分组外壳：只负责标题、必填标记与校验文案的排版，不执行校验、不发请求。
 * 标题与错误文案都传完整的 i18n 键，由本组件统一翻译，避免页面各自拼接语言键。
 */
import { t, type MessageKey } from '../i18n'

withDefaults(
  defineProps<{
    labelKey: MessageKey
    errorKey?: MessageKey
    required?: boolean
  }>(),
  {
    errorKey: undefined,
    required: false,
  },
)
</script>

<style scoped>
.field-group {
  margin-bottom: var(--space-3);
}

.field-group__label {
  color: var(--color-text);
  font-size: var(--font-md);
  margin-bottom: var(--space-1);
}

.field-group__required {
  color: var(--color-danger);
  margin-left: var(--space-1);
}

.field-group__error {
  color: var(--color-danger);
  font-size: var(--font-sm);
  margin-top: var(--space-1);
}
</style>
