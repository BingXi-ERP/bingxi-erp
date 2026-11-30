import { reactive, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import {
  applyProductToForm,
  buildProductCreatePayload,
  buildProductUpdatePayload,
  emptyProductFormState,
  validateProductForm,
  type ProductFormBaseline,
} from '../product-form'
import { productService } from '../services/products'
import type { Product } from '../types'

/** 表单保存成功后广播的事件名；列表与详情用 uni.$on/$off 订阅刷新，避免跨页参数约定。 */
export const PRODUCT_SAVED_EVENT = 'product:saved'

/**
 * 商品新建/编辑共用的表单编排：状态、编辑回显与基线快照、重复提交门、错误显式暴露。
 * 纯逻辑（载荷构造与校验）在 product-form.ts，本文件只做副作用接线。
 */
export function useProductForm() {
  const form = reactive(emptyProductFormState())
  const submitting = ref(false)
  const error = ref('')
  const isEdit = ref(false)
  const productId = ref(0)
  const baseline = ref<ProductFormBaseline | null>(null)

  async function loadForEdit(id: number): Promise<void> {
    isEdit.value = true
    error.value = ''
    if (!Number.isSafeInteger(id) || id <= 0) {
      productId.value = 0
      baseline.value = null
      error.value = t('catalog.invalidProductId')
      logger.error('products.form_load_failed', { code: 'INVALID_PRODUCT_ID' })
      return
    }
    productId.value = id
    try {
      const product: Product = await productService.detail(id)
      baseline.value = applyProductToForm(form, product)
      logger.info('products.form_loaded', { id })
    } catch (loadError) {
      baseline.value = null
      error.value = isAppError(loadError) ? loadError.message : t('catalog.loadFailed')
      logger.error('products.form_load_failed', {
        code: isAppError(loadError) ? loadError.code : 'UNKNOWN_ERROR',
      })
    }
  }

  async function submit(): Promise<Product | null> {
    if (submitting.value) return null
    if (isEdit.value && !baseline.value) {
      if (!error.value) error.value = t('catalog.loadFailed')
      return null
    }
    error.value = ''
    const invalidKey = validateProductForm(form, isEdit.value ? 'update' : 'create')
    if (invalidKey) {
      error.value = t(invalidKey)
      return null
    }
    submitting.value = true
    try {
      const saved =
        isEdit.value && baseline.value
          ? await productService.update(
              productId.value,
              buildProductUpdatePayload(form, baseline.value),
            )
          : await productService.create(buildProductCreatePayload(form))
      uni.$emit(PRODUCT_SAVED_EVENT, saved)
      // 保存反馈走全局 toast 再返回上一页：页面随 navigateBack 销毁，行内提示区不可见。
      uni.showToast({ title: t('catalog.saved'), icon: 'success' })
      uni.navigateBack()
      logger.info('products.form_saved', { id: saved.id, mode: isEdit.value ? 'update' : 'create' })
      return saved
    } catch (submitError) {
      error.value = isAppError(submitError) ? submitError.message : t('catalog.saveFailed')
      logger.error('products.form_submit_failed', {
        code: isAppError(submitError) ? submitError.code : 'UNKNOWN_ERROR',
      })
      return null
    } finally {
      submitting.value = false
    }
  }

  return { form, submitting, error, isEdit, loadForEdit, submit }
}
