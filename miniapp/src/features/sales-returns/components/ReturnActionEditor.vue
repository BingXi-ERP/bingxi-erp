<template>
  <view class="return-action-editor" data-test="return-action-editor">
    <text class="return-action-editor__title">{{ title }}</text>
    <text v-if="action !== 'reject'" class="return-action-editor__hint">{{ confirmText }}</text>
    <WTextarea
      v-else
      v-model="reason"
      :label="t('salesReturns.rejectReason')"
      :required="true"
      data-test="return-action-reason"
    />
    <text v-if="error" class="return-action-editor__error" data-test="return-action-error">
      {{ error }}
    </text>
    <view class="return-action-editor__actions">
      <WButton size="small" @click="emit('cancel')">{{ t('catalog.cancel') }}</WButton>
      <WButton
        size="small"
        type="primary"
        :loading="submitting"
        data-test="return-action-submit"
        @click="submit"
      >
        {{ title }}
      </WButton>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import WButton from '../../../shared/ui/wot/WButton.vue'
import WTextarea from '../../../shared/ui/wot/WTextarea.vue'
import { salesReturnService } from '../services/salesReturns'
import type { SalesReturn } from '../types'

const props = defineProps<{
  salesReturn: SalesReturn
  action: 'submit' | 'approve' | 'reject' | 'execute'
}>()
const emit = defineEmits<{ saved: []; cancel: [] }>()

const reason = ref('')
const submitting = ref(false)
const error = ref('')
const title = computed(() => {
  if (props.action === 'submit') return t('salesReturns.submit')
  if (props.action === 'reject') return t('salesReturns.reject')
  if (props.action === 'execute') return t('salesReturns.execute')
  return t('salesReturns.approve')
})
const confirmText = computed(() => {
  if (props.action === 'submit') return t('salesReturns.submitConfirm')
  if (props.action === 'execute') return t('salesReturns.executeConfirm')
  return t('salesReturns.approveConfirm')
})

async function submit() {
  if (submitting.value) return
  error.value = ''
  if (props.action === 'reject' && !reason.value.trim()) {
    error.value = t('salesReturns.rejectReasonRequired')
    return
  }
  submitting.value = true
  try {
    if (props.action === 'reject') {
      await salesReturnService.reject(props.salesReturn.id, reason.value)
    } else if (props.action === 'submit') {
      await salesReturnService.submit(props.salesReturn.id)
    } else if (props.action === 'execute') {
      await salesReturnService.execute(props.salesReturn.id)
    } else {
      await salesReturnService.approve(props.salesReturn.id)
    }
    logger.info('sales_returns.action_saved', {
      action: props.action,
      returnId: props.salesReturn.id,
    })
    emit('saved')
  } catch (submitError) {
    error.value = isAppError(submitError) ? submitError.message : t('salesReturns.actionFailed')
    logger.error('sales_returns.action_failed', {
      action: props.action,
      code: isAppError(submitError) ? submitError.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>

<style scoped>
.return-action-editor {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  margin-top: var(--space-3);
  padding: var(--space-3);
}

.return-action-editor__title {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.return-action-editor__hint,
.return-action-editor__error {
  color: var(--color-text-secondary);
}

.return-action-editor__error {
  color: var(--color-danger);
}

.return-action-editor__actions {
  display: flex;
  gap: var(--space-2);
  justify-content: flex-end;
}
</style>
