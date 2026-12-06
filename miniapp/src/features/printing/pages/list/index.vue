<template>
  <ListPageTemplate>
    <StateView :status="status" :message="message" :retry="load">
      <view class="printing__list">
        <view
          v-for="task in items"
          :key="task.id"
          class="printing__card"
          data-test="print-task-card"
          @click="openTask(task)"
        >
          <view class="printing__card-main">
            <text class="printing__job-code">{{ task.job_code }}</text>
            <StatusTag domain="print-task" :value="task.status" />
          </view>
          <view class="printing__meta">
            <text>{{ t('printing.docType') }}: {{ task.doc_type }}</text>
            <text>{{ t('printing.target') }}: {{ task.target_name }}</text>
          </view>
        </view>
      </view>
      <WButton v-if="hasMore" block :loading="loading" @click="loadMore">
        {{ t('stateView.loading') }}
      </WButton>
    </StateView>
  </ListPageTemplate>
</template>

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { logger } from '../../../../shared/api/logger'
import { t } from '../../../../shared/i18n'
import StateView from '../../../../shared/ui/StateView.vue'
import StatusTag from '../../../../shared/ui/StatusTag.vue'
import ListPageTemplate from '../../../../shared/ui/templates/ListPageTemplate.vue'
import WButton from '../../../../shared/ui/wot/WButton.vue'
import { usePrintTasks } from '../../composables/usePrintTasks'
import type { PrintTask } from '../../services/printing'

const { items, status, message, hasMore, loading, load, loadMore } = usePrintTasks()

onShow(() => {
  void load()
})

function openTask(task: PrintTask) {
  logger.info('printing.open_task', { taskId: task.id })
  uni.navigateTo({ url: `/features/printing/pages/task/index?id=${task.id}` })
}
</script>

<style scoped>
.printing__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.printing__card {
  background: var(--color-surface);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-card);
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-3);
}

.printing__card-main {
  align-items: center;
  display: flex;
  justify-content: space-between;
}

.printing__job-code {
  color: var(--color-text);
  font-size: var(--font-lg);
  font-weight: 600;
}

.printing__meta {
  color: var(--color-text-secondary);
  display: flex;
  flex-direction: column;
  font-size: var(--font-sm);
  gap: var(--space-1);
}
</style>
