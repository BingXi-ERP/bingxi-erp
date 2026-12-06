import { computed, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { restockService } from '../services/restock'
import type { ReplenishmentSuggestion } from '../types'

/** 补货建议列表：按缺量倒序展示，不落库存分页（后端一次性返回全量建议）。 */
export function useRestockSuggestions() {
  const items = ref<ReplenishmentSuggestion[]>([])
  const total = ref(0)
  const status = ref<'loading' | 'empty' | 'error' | 'success'>('loading')
  const message = ref('')

  async function load() {
    status.value = 'loading'
    message.value = ''
    try {
      const result = await restockService.suggestions()
      items.value = result.suggestions
      total.value = result.total
      status.value = result.suggestions.length === 0 ? 'empty' : 'success'
      logger.info('restock.suggestions_loaded', { total: result.total })
    } catch (error) {
      items.value = []
      total.value = 0
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('restock.loadFailed')
      logger.error('restock.suggestions_load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  const sorted = computed(() =>
    [...items.value].sort((a, b) =>
      Number(a.shortage_quantity) < Number(b.shortage_quantity) ? 1 : -1,
    ),
  )

  return { items: sorted, total, status, message, load }
}
