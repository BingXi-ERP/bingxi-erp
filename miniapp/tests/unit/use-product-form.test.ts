import { beforeEach, describe, expect, it, vi } from 'vitest'

const { create, update, detail } = vi.hoisted(() => ({
  create: vi.fn(),
  update: vi.fn(),
  detail: vi.fn(),
}))
vi.mock('../../src/features/catalog/services/products', () => ({
  productService: { create, update, detail },
}))

const { $emit, navigateBack, showToast } = vi.hoisted(() => ({
  $emit: vi.fn(),
  navigateBack: vi.fn(),
  showToast: vi.fn(),
}))
vi.stubGlobal('uni', { $emit, navigateBack, showToast })

import { FABRIC_TYPE_TOKENS } from '../../src/features/catalog/constants'
import {
  PRODUCT_SAVED_EVENT,
  useProductForm,
} from '../../src/features/catalog/composables/useProductForm'
import { AppError } from '../../src/shared/api/errors'
import { t } from '../../src/shared/i18n'

/**
 * 表单编排层：重复提交门、成功广播与返回、失败显式暴露。
 * 载荷形状细节在 product-form.test.ts 断言，这里只接线行为。
 */

function savedProduct() {
  return {
    id: 9,
    name: '弹力布',
    code: 'P-0009',
    status: 'active',
    product_type: FABRIC_TYPE_TOKENS.accessory,
    standard_price: '9.00',
    lead_time: 5,
  }
}

describe('useProductForm', () => {
  beforeEach(() => {
    create.mockReset()
    update.mockReset()
    detail.mockReset()
    $emit.mockReset()
    navigateBack.mockReset()
    showToast.mockReset()
  })

  it('blocks the wire when local validation fails and shows the message', async () => {
    const form = useProductForm()
    await form.submit()

    expect(form.error.value).toBe(t('catalog.nameRequired'))
    expect(create).not.toHaveBeenCalled()
    expect(navigateBack).not.toHaveBeenCalled()
  })

  it('creates, broadcasts the saved event, toasts and goes back', async () => {
    create.mockResolvedValue(savedProduct())
    const form = useProductForm()
    form.form.text.name = '弹力布'
    form.form.product_type = FABRIC_TYPE_TOKENS.accessory

    const saved = await form.submit()

    expect(saved).toMatchObject({ id: 9 })
    expect(create).toHaveBeenCalledOnce()
    expect($emit).toHaveBeenCalledWith(PRODUCT_SAVED_EVENT, expect.objectContaining({ id: 9 }))
    expect(showToast).toHaveBeenCalledWith(expect.objectContaining({ icon: 'success' }))
    expect(navigateBack).toHaveBeenCalledOnce()
    expect(form.error.value).toBe('')
  })

  it('refuses a second concurrent submit while the first is in flight', async () => {
    let release: (value: ReturnType<typeof savedProduct>) => void = () => {}
    create.mockReturnValue(
      new Promise((resolve) => {
        release = resolve
      }),
    )
    const form = useProductForm()
    form.form.text.name = '弹力布'
    form.form.product_type = FABRIC_TYPE_TOKENS.accessory

    const first = form.submit()
    const second = await form.submit()
    expect(second).toBeNull()
    expect(create).toHaveBeenCalledOnce()

    release(savedProduct())
    await expect(first).resolves.toMatchObject({ id: 9 })
  })

  it('surfaces server errors inline and stays on the page', async () => {
    create.mockRejectedValue(new AppError({ code: 'VALIDATION_ERROR', message: 'server says no' }))
    const form = useProductForm()
    form.form.text.name = '弹力布'
    form.form.product_type = FABRIC_TYPE_TOKENS.accessory

    await expect(form.submit()).resolves.toBeNull()

    expect(form.error.value).toBe('server says no')
    expect(form.submitting.value).toBe(false)
    expect(navigateBack).not.toHaveBeenCalled()
    expect($emit).not.toHaveBeenCalled()
  })

  it('loads the product for editing and updates without code, with the loaded baseline', async () => {
    detail.mockResolvedValue(savedProduct())
    update.mockResolvedValue(savedProduct())
    const form = useProductForm()

    await form.loadForEdit(9)
    expect(form.form.text.name).toBe('弹力布')
    expect(form.form.decimals.standard_price).toBe('9.00')

    form.form.text.name = '弹力布改名'
    await form.submit()

    expect(update).toHaveBeenCalledOnce()
    const [id, payload] = update.mock.calls[0] ?? []
    expect(id).toBe(9)
    expect(payload).not.toHaveProperty('code')
    expect(payload).not.toHaveProperty('category_id')
    expect(payload.name).toBe('弹力布改名')
    expect($emit).toHaveBeenCalledWith(PRODUCT_SAVED_EVENT, expect.objectContaining({ id: 9 }))
  })

  it('refuses to submit an edit whose baseline never loaded', async () => {
    detail.mockRejectedValue(new AppError({ code: 'NOT_FOUND', message: 'gone' }))
    const form = useProductForm()

    await form.loadForEdit(404)
    expect(form.error.value).toBe('gone')

    await expect(form.submit()).resolves.toBeNull()
    expect(update).not.toHaveBeenCalled()
    expect(create).not.toHaveBeenCalled()
  })

  it('blocks an invalid edit id instead of falling back to create', async () => {
    const form = useProductForm()

    await form.loadForEdit(Number('not-a-number'))
    expect(form.isEdit.value).toBe(true)
    expect(form.error.value).toBe(t('catalog.invalidProductId'))
    expect(detail).not.toHaveBeenCalled()

    form.form.text.name = '不应新建'
    form.form.product_type = FABRIC_TYPE_TOKENS.accessory
    await expect(form.submit()).resolves.toBeNull()
    expect(create).not.toHaveBeenCalled()
    expect(update).not.toHaveBeenCalled()
  })
})
