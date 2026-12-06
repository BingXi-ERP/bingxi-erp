import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t, type MessageKey } from '../../../shared/i18n'
import { deliveryService } from '../deliveries/deliveries'
import type { Delivery } from '../deliveries/types'

export function useDeliveries(getOrderId: () => number) {
  const items = ref<Delivery[]>([])
  const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
  const message = ref('')
  const busy = ref(false)

  async function load() {
    const orderId = getOrderId()
    status.value = 'loading'
    message.value = ''
    try {
      const list = await deliveryService.list(orderId)
      items.value = list
      status.value = list.length === 0 ? 'empty' : 'success'
      logger.info('deliveries.loaded', { orderId, total: list.length })
    } catch (error) {
      items.value = []
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('deliveries.loadFailed')
      logger.error('deliveries.load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  async function run(action: () => Promise<void>, successKey: MessageKey): Promise<boolean> {
    if (busy.value) return false
    busy.value = true
    message.value = ''
    try {
      await action()
      logger.info('deliveries.action_done', { orderId: getOrderId() })
      uni.showToast({ title: t(successKey), icon: 'success' })
      await load()
      return true
    } catch (error) {
      message.value = isAppError(error) ? error.message : t('deliveries.actionFailed')
      logger.error('deliveries.action_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      uni.showToast({ title: message.value, icon: 'none' })
      return false
    } finally {
      busy.value = false
    }
  }

  return { items, status, message, busy, load, run }
}
