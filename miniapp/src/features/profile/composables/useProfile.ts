import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { profileService } from '../services/profile'
import type { Profile } from '../types'

export function useProfile() {
  const profile = ref<Profile | null>(null)
  const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
  const message = ref('')

  async function load() {
    status.value = 'loading'
    message.value = ''
    try {
      const result = await profileService.me()
      profile.value = result
      status.value = 'success'
      logger.info('profile.loaded', { userId: result.id })
    } catch (error) {
      profile.value = null
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('profile.loadFailed')
      logger.error('profile.load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  return { profile, status, message, load }
}
