import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { profileService } from '../services/profile'
import type { Profile, UpdateProfileInput } from '../types'

export function useEditProfile() {
  const submitting = ref(false)
  const message = ref('')

  async function save(input: UpdateProfileInput): Promise<Profile | null> {
    submitting.value = true
    message.value = ''
    try {
      const updated = await profileService.updateProfile(input)
      logger.info('profile.updated', { userId: updated.id })
      return updated
    } catch (error) {
      message.value = isAppError(error) ? error.message : t('profile.updateFailed')
      logger.error('profile.update_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return null
    } finally {
      submitting.value = false
    }
  }

  return { submitting, message, save }
}
