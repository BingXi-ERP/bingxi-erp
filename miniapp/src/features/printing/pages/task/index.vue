<template>
  <DetailPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view v-if="task" class="printing__detail">
        <view class="printing__detail-title">
          <text class="printing__job-code">{{ task.job_code }}</text>
          <StatusTag domain="print-task" :value="task.status" />
        </view>
        <view class="printing__detail-row">
          <text>{{ t('printing.target') }}</text>
          <text>{{ task.target_name }}</text>
        </view>
        <view class="printing__detail-row">
          <text>{{ t('printing.backend') }}</text>
          <text>{{ task.backend_kind }}</text>
        </view>
        <view class="printing__detail-row">
          <text>{{ t('printing.copies') }}</text>
          <text>{{ task.copies }}</text>
        </view>
        <view v-if="task.external_job_id" class="printing__detail-row">
          <text>{{ t('printing.externalJob') }}</text>
          <text>{{ task.external_job_id }}</text>
        </view>
        <view v-if="task.error_message" class="printing__error">{{ task.error_message }}</view>
      </view>
    </StateView>

    <template #footer>
      <WButton block :loading="loading" @click="load">{{ t('printing.refresh') }}</WButton>
    </template>
  </DetailPageTemplate>
</template>

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { logger } from '../../../../shared/api/logger'
import { isAppError } from '../../../../shared/api/response'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import DetailPageTemplate from '../../../../shared/ui/templates/DetailPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { printingService, type PrintTask } from '../../services/printing'

const task = ref<PrintTask | null>(null)
const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
const message = ref('')
const loading = ref(false)
const taskId = ref(0)

onLoad((query) => {
  taskId.value = Number(query?.id)
  void load()
})

async function load() {
  loading.value = true
  status.value = 'loading'
  message.value = ''
  try {
    task.value = await printingService.get(taskId.value)
    status.value = 'success'
    logger.info('printing.task_loaded', { taskId: taskId.value, taskStatus: task.value.status })
  } catch (error) {
    task.value = null
    status.value = 'error'
    message.value = isAppError(error) ? error.message : t('printing.loadFailed')
    logger.error('printing.task_load_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    loading.value = false
  }
}
</script>

<style scoped>
.printing__detail {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  padding: var(--space-4);
}

.printing__detail-title,
.printing__detail-row {
  display: flex;
  gap: var(--space-3);
  justify-content: space-between;
}

.printing__detail-title,
.printing__detail-row {
  align-items: center;
}

.printing__detail-row {
  border-top: var(--hairline) solid var(--color-border);
  color: var(--color-text-secondary);
  padding: var(--space-3) 0;
}

.printing__job-code {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.printing__error {
  color: var(--color-danger);
  margin-top: var(--space-3);
}
</style>
