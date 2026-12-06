import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { restockService } from '../services/restock'

interface ThresholdConfig {
  safety_factor: string
  critical_threshold: string
  severe_threshold: string
}

const EMPTY: ThresholdConfig = {
  safety_factor: '',
  critical_threshold: '',
  severe_threshold: '',
}

export function useRestockThreshold() {
  const config = ref<ThresholdConfig>({ ...EMPTY })
  const status = ref<'loading' | 'error' | 'success'>('loading')
  const message = ref('')
  const submitting = ref(false)

  async function load() {
    status.value = 'loading'
    message.value = ''
    try {
      config.value = await restockService.loadThreshold()
      status.value = 'success'
      logger.info('restock.threshold_loaded')
    } catch (error) {
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('restock.loadFailedThreshold')
      logger.error('restock.threshold_load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  async function save(): Promise<boolean> {
    submitting.value = true
    message.value = ''
    try {
      await restockService.saveThreshold(config.value)
      logger.info('restock.threshold_saved')
      return true
    } catch (error) {
      message.value = isAppError(error) ? error.message : t('restock.saveFailed')
      logger.error('restock.threshold_save_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return false
    } finally {
      submitting.value = false
    }
  }

  return { config, status, message, submitting, load, save }
}
