import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { aboutService } from '../services/about'
import type { CompanyProfile } from '../services/about'

export function useAbout() {
  const profile = ref<CompanyProfile | null>(null)
  const status = ref<'loading' | 'error' | 'success'>('loading')
  const message = ref('')

  async function load() {
    status.value = 'loading'
    message.value = ''
    try {
      profile.value = await aboutService.load()
      status.value = 'success'
      logger.info('about.loaded')
    } catch (error) {
      profile.value = null
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('about.loadFailed')
      logger.error('about.load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  return { profile, status, message, load }
}

/** 小程序版本：正式版取 miniProgram.version，开发/体验版可能为空，返回空串由页面显示占位。 */
export function readAppVersion(): string {
  try {
    const info = uni.getAccountInfoSync()
    return info.miniProgram.version ?? ''
  } catch {
    return ''
  }
}
