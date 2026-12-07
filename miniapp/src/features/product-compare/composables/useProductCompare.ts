import { ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { productService } from '../../catalog/services/products'
import type { Product } from '../../catalog/types'

const MAX_COMPARE = 4

/** 商品对比：搜索选择 2-4 个商品并排对比关键参数。 */
export function useProductCompare() {
  const keyword = ref('')
  const candidates = ref<Product[]>([])
  const selected = ref<Product[]>([])
  const status = ref<'empty' | 'loading' | 'error' | 'success'>('empty')
  const message = ref('')

  async function search() {
    if (keyword.value.trim().length === 0) {
      candidates.value = []
      status.value = 'empty'
      return
    }
    status.value = 'loading'
    message.value = ''
    try {
      const result = await productService.list({
        search: keyword.value.trim(),
        page: 1,
        page_size: 20,
      })
      candidates.value = result.items
      status.value = result.items.length === 0 ? 'empty' : 'success'
      logger.info('product_compare.searched', { total: result.total })
    } catch (error) {
      candidates.value = []
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('productCompare.searchFailed')
      logger.error('product_compare.search_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
    }
  }

  function toggle(product: Product): boolean {
    const exists = selected.value.some((item) => item.id === product.id)
    if (exists) {
      selected.value = selected.value.filter((item) => item.id !== product.id)
      return true
    }
    if (selected.value.length >= MAX_COMPARE) {
      uni.showToast({ title: t('productCompare.limitReached'), icon: 'none' })
      return false
    }
    selected.value = [...selected.value, product]
    return true
  }

  function isSelected(id: number): boolean {
    return selected.value.some((item) => item.id === id)
  }

  function remove(id: number) {
    selected.value = selected.value.filter((item) => item.id !== id)
  }

  return {
    keyword,
    candidates,
    selected,
    status,
    message,
    maxCompare: MAX_COMPARE,
    search,
    toggle,
    isSelected,
    remove,
  }
}
