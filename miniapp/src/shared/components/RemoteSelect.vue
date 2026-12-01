<template>
  <view class="remote-select" data-test="remote-select">
    <view v-if="label" class="remote-select__label">{{ label }}</view>
    <input
      class="remote-select__keyword"
      data-test="keyword"
      :value="keyword"
      :placeholder="placeholder"
      :disabled="disabled"
      @input="onKeywordInput"
    />
    <view v-if="loading" class="remote-select__hint" data-test="loading">
      {{ t('remoteSelect.loading') }}
    </view>
    <view v-else-if="error !== null" class="remote-select__error" data-test="error">
      <text data-test="error-message">{{ errorMessage }}</text>
      <button size="mini" data-test="retry" @click="load">{{ t('remoteSelect.retry') }}</button>
    </view>
    <view v-else class="remote-select__options">
      <view v-if="options.length === 0" class="remote-select__hint" data-test="empty">
        {{ t('remoteSelect.empty') }}
      </view>
      <view
        v-for="option in options"
        :key="option.id"
        class="remote-select__option"
        :class="{ 'remote-select__option--active': option.id === modelValue }"
        :data-test="`option-${option.id}`"
        @click="select(option)"
      >
        <text>{{ option.label }}</text>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 远程选项选择器：数据获取完全由注入的 loader 承担，组件自身不发请求。
 * 关键词变化会重新加载；过期响应不得覆盖新结果，失败必须留痕并给出重试入口。
 */
import { computed, onUnmounted, ref, watch } from 'vue'
import { logger } from '../api/logger'
import { t, type MessageKey } from '../i18n'

interface RemoteSelectOption {
  id: number
  label: string
}

/**
 * loader 是选项的唯一数据源，返回值必须逐项严格校验：非数组、缺键、错类型一律显式抛错，
 * 由 load 的 catch 统一落错误态与日志；空数组只可能是 loader 真实返回的合法空结果。
 */
function assertOptions(value: unknown): RemoteSelectOption[] {
  if (!Array.isArray(value)) {
    throw new Error('RemoteSelect loader must resolve to an array of options')
  }
  value.forEach((option: unknown, index) => {
    if (
      typeof option !== 'object' ||
      option === null ||
      Array.isArray(option) ||
      !Number.isInteger((option as Record<string, unknown>).id) ||
      typeof (option as Record<string, unknown>).label !== 'string'
    ) {
      throw new Error(
        `RemoteSelect loader option ${index} must contain an integer id and a string label`,
      )
    }
  })
  return value as RemoteSelectOption[]
}

const props = withDefaults(
  defineProps<{
    loader: (keyword: string) => Promise<RemoteSelectOption[]>
    modelValue: number | null
    label?: string
    placeholder?: string
    disabled?: boolean
  }>(),
  {
    label: '',
    placeholder: () => t('remoteSelect.placeholder'),
    disabled: false,
  },
)

const emit = defineEmits<{ 'update:modelValue': [value: number | null] }>()

const keyword = ref('')
const options = ref<RemoteSelectOption[]>([])
const loading = ref(false)
const error = ref<MessageKey | null>(null)
const errorMessage = computed(() => (error.value === null ? '' : t(error.value)))

let requestId = 0
let disposed = false

onUnmounted(() => {
  disposed = true
})

async function load(): Promise<void> {
  const current = ++requestId
  loading.value = true
  error.value = null
  try {
    const loaded = await props.loader(keyword.value)
    if (disposed || current !== requestId) return
    options.value = assertOptions(loaded)
  } catch (cause) {
    if (disposed || current !== requestId) return
    // 失败不伪造空选项列表：保留上一次有效结果（被错误态遮挡），错误与日志如实暴露失败。
    error.value = 'remoteSelect.loadFailed'
    logger.error('remoteSelect.load_failed', {
      reason: cause instanceof Error ? cause.message : String(cause),
    })
  } finally {
    if (!disposed && current === requestId) loading.value = false
  }
}

function onKeywordInput(event: Event): void {
  keyword.value = (event.target as HTMLInputElement).value
}

function select(option: RemoteSelectOption): void {
  if (props.disabled) return
  emit('update:modelValue', option.id)
}

watch(keyword, load, { immediate: true })
</script>

<style scoped>
.remote-select {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-2);
}

.remote-select__label {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  margin-bottom: var(--space-1);
}

.remote-select__keyword {
  border: var(--hairline) solid var(--color-border);
  border-radius: var(--radius-sm);
  font-size: var(--font-md);
  padding: var(--space-2);
  width: 100%;
}

.remote-select__hint {
  color: var(--color-text-secondary);
  font-size: var(--font-sm);
  padding: var(--space-2);
}

.remote-select__error {
  align-items: center;
  color: var(--color-danger);
  display: flex;
  font-size: var(--font-sm);
  justify-content: space-between;
  padding: var(--space-2);
}

.remote-select__option {
  border-bottom: var(--hairline) solid var(--color-border);
  font-size: var(--font-md);
  padding: var(--space-2);
}

.remote-select__option--active {
  background: var(--color-primary-light);
  color: var(--color-primary);
}
</style>
