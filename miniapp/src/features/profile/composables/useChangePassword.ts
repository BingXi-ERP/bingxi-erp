import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { profileService } from '../services/profile'

export function useChangePassword() {
  const submitting = ref(false)
  const status = ref<'idle' | 'error' | 'success'>('idle')
  const message = ref('')

  async function submit(oldPassword: string, newPassword: string): Promise<boolean> {
    submitting.value = true
    status.value = 'idle'
    message.value = ''
    try {
      await profileService.changePassword({
        old_password: oldPassword,
        new_password: newPassword,
      })
      status.value = 'success'
      message.value = t('profile.passwordChanged')
      logger.info('profile.password_changed')
      return true
    } catch (error) {
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('profile.passwordChangeFailed')
      logger.error('profile.password_change_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      return false
    } finally {
      submitting.value = false
    }
  }

  return { submitting, status, message, submit }
}
