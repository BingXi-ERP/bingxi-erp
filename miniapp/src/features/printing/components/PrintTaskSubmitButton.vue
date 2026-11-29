<template>
  <PermissionButton
    :permission="permission"
    :can="can"
    :loading="submitting"
    data-test="print-task-submit"
    @click="submit"
  >
    {{ t('printing.submit') }}
  </PermissionButton>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import PermissionButton from '../../../shared/ui/PermissionButton.vue'
import { printingService } from '../services/printing'

const props = defineProps<{
  docType: string
  docId: number
  targetName: string
  permission: string
  can: (permission: string | string[]) => boolean
}>()
const submitting = ref(false)

async function submit() {
  if (submitting.value) return
  submitting.value = true
  try {
    const task = await printingService.create({
      doc_type: props.docType,
      doc_id: props.docId,
      target_name: props.targetName,
      copies: 1,
    })
    logger.info('printing.task_created', {
      docType: props.docType,
      docId: props.docId,
      taskId: task.id,
    })
    uni.navigateTo({ url: `/features/printing/pages/task/index?id=${task.id}` })
  } catch (error) {
    uni.showToast({
      title: isAppError(error) ? error.message : t('printing.submitFailed'),
      icon: 'none',
    })
    logger.error('printing.task_create_failed', {
      code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
    })
  } finally {
    submitting.value = false
  }
}
</script>
