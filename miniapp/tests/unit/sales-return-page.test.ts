import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const {
  detail,
  items,
  list,
  reject,
  submit,
  downloadDocument,
  previewDocument,
  navigateTo,
  session,
} = vi.hoisted(() => ({
  detail: vi.fn(),
  items: vi.fn(),
  list: vi.fn(),
  reject: vi.fn(),
  submit: vi.fn(),
  downloadDocument: vi.fn(),
  previewDocument: vi.fn(),
  navigateTo: vi.fn(),
  session: {
    can: vi.fn((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.every((entry) =>
        ['sales-returns:read', 'sales-returns:create', 'sales-returns:reject'].includes(entry),
      )
    }),
  },
}))

vi.mock('@dcloudio/uni-app', () => ({
  onLoad: (callback: (query: Record<string, string>) => void) => callback({ id: '4' }),
  onReachBottom: vi.fn(),
}))
vi.stubGlobal('uni', { navigateTo })
vi.mock('../../src/features/auth/stores/session', () => ({ useSessionStore: () => session }))
vi.mock('../../src/features/sales-returns/services/salesReturns', () => ({
  salesReturnService: { detail, items, list, reject, submit },
}))
vi.mock('../../src/features/printing', () => ({
  downloadDocument,
  previewDocument,
  PrintTaskSubmitButton: { template: '<button data-test="print-task-submit"><slot /></button>' },
}))

import SalesReturnListPage from '../../src/features/sales-returns/pages/list/index.vue'
import SalesReturnDetailPage from '../../src/features/sales-returns/pages/detail/index.vue'

const salesReturn = {
  id: 4,
  return_no: 'SR-4',
  sales_order_id: 11,
  customer_id: 7,
  return_date: '2026-11-28',
  warehouse_id: 2,
  reason: '质量问题: 瑕疵',
  status: 'SUBMITTED',
  total_amount: '113.00',
  remarks: null,
  approved_by: null,
  approved_at: null,
  rejected_reason: null,
  created_by: 1,
  created_at: '2026-11-28T00:00:00Z',
  updated_at: '2026-11-28T00:00:00Z',
  customer_name: '测试客户',
  sales_order_no: 'SO-11',
}

const returnItem = {
  id: 8,
  return_id: 4,
  line_no: 1,
  product_id: 3,
  quantity: '4.00',
  quantity_alt: '0.72',
  unit_price: '25.00',
  unit_price_foreign: '0.00',
  discount_percent: '0.00',
  tax_percent: '13.00',
  subtotal: '100.00',
  tax_amount: '13.00',
  discount_amount: '0.00',
  total_amount: '113.00',
  notes: null,
  created_at: '2026-11-28T00:00:00Z',
  updated_at: '2026-11-28T00:00:00Z',
  color_no: '黑色',
  dye_lot_no: '缸-1',
  batch_no: '批-1',
  product_name: '全棉坯布',
  product_code: 'P-0003',
}

const global = {
  stubs: {
    AppTabBar: true,
    CustomerPicker: true,
    FormPageTemplate: { template: '<div><slot /><slot name="footer" /></div>' },
    ListPageTemplate: {
      template: '<div><slot name="filter" /><slot /><slot name="footer" /></div>',
    },
    DetailPageTemplate: {
      template: '<div><slot /><slot name="footer" /></div>',
    },
    MoneyText: { props: ['value'], template: '<span>{{ value }}</span>' },
    ProductPicker: true,
    StatusTag: { props: ['value'], template: '<span>{{ value }}</span>' },
    WButton: {
      props: ['disabled', 'loading'],
      emits: ['click'],
      template:
        '<button :disabled="disabled || loading" @click="$emit(\'click\')"><slot /></button>',
    },
    WInput: {
      props: ['modelValue'],
      emits: ['update:modelValue'],
      template:
        '<input :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
    WSelect: true,
    WTextarea: {
      props: ['modelValue'],
      emits: ['update:modelValue'],
      template:
        '<textarea :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
  },
}

describe('sales return pages', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    list.mockResolvedValue({ items: [salesReturn], total: 1, page: 1, page_size: 10 })
    detail.mockResolvedValue(salesReturn)
    items.mockResolvedValue([returnItem])
    reject.mockResolvedValue({ ...salesReturn, status: 'REJECTED' })
    submit.mockResolvedValue({ ...salesReturn, status: 'SUBMITTED' })
    downloadDocument.mockResolvedValue({ fileName: 'SR-4.docx' })
    previewDocument.mockResolvedValue(undefined)
    session.can.mockImplementation((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.every((entry) =>
        [
          'sales-returns:read',
          'sales-returns:create',
          'sales-returns:reject',
          'sales-returns:submit',
          'sales-returns:print',
        ].includes(entry),
      )
    })
  })

  it('loads and renders the real sales return list', async () => {
    const wrapper = mount(SalesReturnListPage, { global })
    await flushPromises()

    expect(list).toHaveBeenCalledWith({ page: 1, page_size: 10, return_no: '' })
    expect(wrapper.find('[data-test="sales-return-card"]').text()).toContain('SR-4')
    expect(wrapper.find('[data-test="sales-return-card"]').text()).toContain('测试客户')
    expect(wrapper.find('[data-test="sales-return-card"]').text()).toContain('113.00')
  })

  it('starts return creation from the order selector when no source order is present', async () => {
    const wrapper = mount(SalesReturnListPage, { global })
    await flushPromises()

    const createButton = wrapper
      .findAll('button')
      .find((button) => button.text().includes('新建退货'))
    expect(createButton).toBeDefined()
    await createButton!.trigger('click')

    expect(navigateTo).toHaveBeenCalledWith({
      url: '/features/orders/pages/list/index?mode=select-return',
    })
  })

  it('shows a retryable list error and reloads on retry', async () => {
    list.mockRejectedValueOnce(new Error('network unavailable'))
    const wrapper = mount(SalesReturnListPage, { global })
    await flushPromises()

    expect(wrapper.find('[data-test="sales-return-card"]').exists()).toBe(false)
    await wrapper.find('.state-view__retry').trigger('click')
    await flushPromises()

    expect(list).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-test="sales-return-card"]').exists()).toBe(true)
  })

  it('loads return details and items before rendering the detail page', async () => {
    const wrapper = mount(SalesReturnDetailPage, { global })
    await flushPromises()

    expect(detail).toHaveBeenCalledWith(4)
    expect(items).toHaveBeenCalledWith(4)
    expect(wrapper.find('[data-test="sales-return-detail"]').text()).toContain('SR-4')
    expect(wrapper.find('[data-test="sales-return-item"]').text()).toContain('全棉坯布')
    expect(wrapper.find('[data-test="sales-return-item"]').text()).toContain('4.00')
  })

  it('submits a draft return through the submit action and reloads it', async () => {
    detail.mockResolvedValue({ ...salesReturn, status: 'DRAFT' })
    const wrapper = mount(SalesReturnDetailPage, { global })
    await flushPromises()

    await wrapper.find('[data-test="sales-return-submit"]').trigger('click')
    await wrapper.find('[data-test="return-action-submit"]').trigger('click')
    await flushPromises()

    expect(submit).toHaveBeenCalledWith(4)
    expect(detail).toHaveBeenCalledTimes(2)
  })

  it('submits a rejection reason and reloads the updated return', async () => {
    const wrapper = mount(SalesReturnDetailPage, { global })
    await flushPromises()

    await wrapper.find('[data-test="sales-return-reject"]').trigger('click')
    await wrapper.find('[data-test="return-action-reason"]').setValue('商品破损')
    await wrapper.find('[data-test="return-action-submit"]').trigger('click')
    await flushPromises()

    expect(reject).toHaveBeenCalledWith(4, '商品破损')
    expect(detail).toHaveBeenCalledTimes(2)
    expect(items).toHaveBeenCalledTimes(2)
  })

  it('downloads and previews the real sales return print document', async () => {
    const wrapper = mount(SalesReturnDetailPage, { global })
    await flushPromises()

    await wrapper.find('[data-test="sales-return-print"]').trigger('click')
    await flushPromises()

    expect(downloadDocument).toHaveBeenCalledWith(
      '/api/v1/erp/sales/sales-returns/{id}/print',
      { id: 4 },
      'SR-4',
    )
    expect(previewDocument).toHaveBeenCalledWith({ fileName: 'SR-4.docx' })
  })

  it('does not render a rejection action without permission', async () => {
    session.can.mockReturnValue(false)
    const wrapper = mount(SalesReturnDetailPage, { global })
    await flushPromises()

    expect(wrapper.find('[data-test="sales-return-reject"]').exists()).toBe(false)
  })
})
