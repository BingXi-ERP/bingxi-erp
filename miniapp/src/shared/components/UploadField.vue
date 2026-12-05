<template>
  <view class="upload-field" data-test="upload-field">
    <view v-if="labelKey" class="upload-field__label">{{ t(labelKey) }}</view>
    <text class="upload-field__value" data-test="value">{{
      modelValue ?? t('uploadField.empty')
    }}</text>
    <view class="upload-field__actions">
      <button size="mini" data-test="pick" :disabled="uploading" @click="pick">
        {{ uploading ? t('uploadField.uploading') : t('uploadField.pick') }}
      </button>
      <button v-if="modelValue !== null" size="mini" data-test="clear" @click="clear">
        {{ t('uploadField.clear') }}
      </button>
    </view>
    <view v-if="error !== null" class="upload-field__error" data-test="error">{{
      errorMessage
    }}</view>
  </view>
</template>

<script setup lang="ts">
/**
 * 上传字段：选文件与上传都交给注入的 service 回调，组件不触碰网络层。
 * 上传失败显式留痕并展示错误，保留原有值，由用户决定是否重试。
 */
import { computed, ref } from 'vue'
import { logger } from '../api/logger'
import { t, type MessageKey } from '../i18n'

const props = withDefaults(
  defineProps<{
    pickFile: () => Promise<string>
    upload: (filePath: string) => Promise<string>
    modelValue: string | null
    labelKey?: MessageKey
  }>(),
  {
    labelKey: undefined,
  },
)

const emit = defineEmits<{ 'update:modelValue': [value: string | null] }>()

const uploading = ref(false)
const error = ref<MessageKey | null>(null)
const errorMessage = computed(() => (error.value === null ? '' : t(error.value)))

async function pick(): Promise<void> {
  if (uploading.value) return
  uploading.value = true
  error.value = null
  try {
    const filePath = await props.pickFile()
    const uploaded = await props.upload(filePath)
    if (typeof uploaded !== 'string' || uploaded === '') {
      throw new Error('Upload service must return a non-empty file identifier')
    }
    emit('update:modelValue', uploaded)
  } catch (cause) {
    error.value = 'uploadField.failed'
    logger.error('uploadField.upload_failed', {
      reason: cause instanceof Error ? cause.message : String(cause),
    })
  } finally {
    uploading.value = false
  }
}

function clear(): void {
  error.value = null
  emit('update:modelValue', null)
}
</script>

<style scoped>
.upload-field {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-2);
}

.upload-field__label {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  margin-bottom: var(--space-1);
}

.upload-field__value {
  display: block;
  font-size: var(--font-md);
  overflow-wrap: anywhere;
  padding: var(--space-2) 0;
}

.upload-field__actions {
  display: flex;
  gap: var(--space-2);
}

.upload-field__error {
  color: var(--color-danger);
  font-size: var(--font-sm);
  margin-top: var(--space-1);
}
</style>
