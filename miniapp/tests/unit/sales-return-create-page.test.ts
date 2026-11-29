import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const {
  createHeader,
  createItem,
  detail,
  list,
  navigateTo,
  redirectTo,
  routeQuery,
  session,
  warehouseSelect,
} = vi.hoisted(() => ({
  createHeader: vi.fn(),
  createItem: vi.fn(),
  detail: vi.fn(),
  list: vi.fn(),
  navigateTo: vi.fn(),
  redirectTo: vi.fn(),
  routeQuery: { current: {} as Record<string, string> },
  session: { can: vi.fn(() => true) },
  warehouseSelect: vi.fn(),
}))

vi.mock('@dcloudio/uni-app', () => ({
  onLoad: (callback: (query: Record<string, string>) => void) => callback(routeQuery.current),
  onReachBottom: vi.fn(),
}))
vi.stubGlobal('uni', { navigateTo, redirectTo })
vi.mock('../../src/shared/i18n', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../src/shared/i18n')>()),
  t: (key: string) => key,
}))
vi.mock('../../src/features/auth/stores/session', () => ({ useSessionStore: () => session }))
vi.mock('../../src/features/orders/services/orders', () => ({
  orderService: { detail },
}))
vi.mock('../../src/features/catalog/services/warehouses', () => ({
  warehouseService: { select: warehouseSelect },
}))
vi.mock('../../src/features/sales-returns/services/salesReturns', () => ({
  salesReturnService: { createHeader, createItem },
}))
vi.mock('../../src/features/orders/composables/useOrders', () => ({
  useOrders: () => ({
    items: [
      {
        id: 11,
        order_no: 'SO-11',
        status: 'shipped',
        customer_name: '测试客户',
        total_amount: '250.00',
      },
    ],
    status: 'success',
    message: '',
    filters: {},
    loading: false,
    hasMore: false,
    load: list,
    loadMore: vi.fn(),
  }),
}))

import SalesReturnCreatePage from '../../src/features/sales-returns/pages/create/index.vue'
import OrderListPage from '../../src/features/orders/pages/list/index.vue'
import OrderDetailPage from '../../src/features/orders/pages/detail/index.vue'

const warehouse = {
  id: 2,
  warehouse_code: 'WH-02',
  warehouse_name: '二号仓库',
  address: null,
  city: null,
  province: null,
  country: null,
  postal_code: null,
  phone: null,
  contact_person: null,
  is_default: false,
  email: null,
  manager_id: null,
  is_active: true,
  notes: null,
  warehouse_type: null,
  capacity: null,
  created_at: '2026-11-01T00:00:00Z',
  updated_at: '2026-11-01T00:00:00Z',
}

const createdReturn = {
  id: 31,
  return_no: 'SR-31',
  sales_order_id: 11,
  customer_id: 7,
  return_date: '2026-11-30',
  warehouse_id: 2,
  reason: '质量问题',
  status: 'DRAFT',
  total_amount: '113.00',
  remarks: null,
  approved_by: null,
  approved_at: null,
  rejected_reason: null,
  created_by: 1,
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
}

const order = {
  id: 11,
  order_no: 'SO-11',
  customer_id: 7,
  customer_name: '测试客户',
  status: 'shipped',
  total_amount: '250.00',
  balance_amount: '0.00',
  items: [
    {
      id: 21,
      order_id: 11,
      product_id: 3,
      product_name: '全棉坯布',
      product_code: 'P-0003',
      quantity: '10.00',
      shipped_quantity: '6.00',
      unit_price: '25.00',
      tax_percent: '13.00',
      color_no: '黑色',
    },
  ],
}

const global = {
  stubs: {
    AppTabBar: true,
    CustomerPicker: {
      props: ['modelValue', 'customer', 'label', 'disabled'],
      template:
        '<span data-test="customer-picker" :data-customer-id="modelValue">{{ customer?.customer_name }}</span>',
    },
    DetailPageTemplate: { template: '<div><slot /><slot name="footer" /></div>' },
    FormPageTemplate: { template: '<div><slot /><slot name="footer" /></div>' },
    ListPageTemplate: {
      template: '<div><slot name="filter" /><slot /><slot name="footer" /></div>',
    },
    MoneyText: { props: ['value'], template: '<span>{{ value }}</span>' },
    PermissionButton: {
      props: ['permission', 'can', 'loading'],
      emits: ['click'],
      template: '<button :disabled="loading" @click="$emit(\'click\')"><slot /></button>',
    },
    PrintTaskSubmitButton: true,
    StateView: {
      props: ['status', 'message', 'retry'],
      template:
        '<div v-if="status === \'error\'" class="state-view__error">{{ message }}</div><div v-else-if="status === \'empty\'" class="state-view__empty">{{ message }}</div><slot v-else-if="status === \'success\'" />',
    },
    StatusTag: { props: ['value'], template: '<span>{{ value }}</span>' },
    WButton: {
      props: ['disabled', 'loading'],
      emits: ['click'],
      template:
        '<button :disabled="disabled || loading" @click="$emit(\'click\')"><slot /></button>',
    },
    WInput: {
      props: ['modelValue', 'label', 'type'],
      emits: ['update:modelValue'],
      template:
        '<input :type="type" :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
    WSelect: {
      props: ['modelValue', 'options', 'label', 'loading'],
      emits: ['update:modelValue'],
      template:
        '<select :value="modelValue" @change="$emit(\'update:modelValue\', Number($event.target.value))"><option value="">请选择</option><option v-for="option in options" :key="option.value" :value="option.value">{{ option.label }}</option></select>',
    },
    WTextarea: {
      props: ['modelValue', 'label'],
      emits: ['update:modelValue'],
      template:
        '<textarea :value="modelValue" @input="$emit(\'update:modelValue\', $event.target.value)" />',
    },
  },
}

afterEach(() => {
  vi.useRealTimers()
})

describe('sales return source-order navigation', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    routeQuery.current = { id: '11', mode: 'select-return' }
    detail.mockResolvedValue(order)
  })

  it('opens return creation with the selected order id in selection mode', async () => {
    const wrapper = mount(OrderListPage, { global })

    await wrapper.find('[data-test="order-card"]').trigger('click')

    expect(navigateTo).toHaveBeenCalledWith({
      url: '/features/sales-returns/pages/create/index?order_id=11',
    })
  })

  it.each(['shipped', 'partial_shipped', 'completed'])(
    'offers return creation for a %s order',
    async (status) => {
      detail.mockResolvedValue({ ...order, status })
      const wrapper = mount(OrderDetailPage, { global })
      await flushPromises()

      const button = wrapper.find('[data-test="order-return"]')
      expect(button.exists()).toBe(true)
      await button.trigger('click')

      expect(navigateTo).toHaveBeenCalledWith({
        url: '/features/sales-returns/pages/create/index?order_id=11',
      })
    },
  )

  it('does not offer return creation before the order has shipped', async () => {
    detail.mockResolvedValue({ ...order, status: 'approved' })
    const wrapper = mount(OrderDetailPage, { global })
    await flushPromises()

    expect(wrapper.find('[data-test="order-return"]').exists()).toBe(false)
  })
})

describe('sales return creation from a source order', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-11-30T12:00:00'))
    routeQuery.current = { order_id: '11' }
    detail.mockResolvedValue(order)
    warehouseSelect.mockResolvedValue([warehouse])
    createHeader.mockResolvedValue(createdReturn)
    createItem.mockResolvedValue({ id: 41 })
  })

  it.each([undefined, 'abc', '0', '-1', '1.5'])(
    'rejects a missing or invalid source order id (%s)',
    async (orderId) => {
      routeQuery.current = orderId === undefined ? {} : { order_id: orderId }
      const wrapper = mount(SalesReturnCreatePage, { global })
      await flushPromises()

      expect(detail).not.toHaveBeenCalled()
      expect(warehouseSelect).not.toHaveBeenCalled()
      expect(wrapper.find('.state-view__error').exists()).toBe(true)
      expect(wrapper.find('[data-test="sales-return-submit"]').attributes('disabled')).toBeDefined()
    },
  )

  it('loads the real order and seeds customer, date, shipped limit, price and tax', async () => {
    const wrapper = mount(SalesReturnCreatePage, { global })
    await flushPromises()

    expect(detail).toHaveBeenCalledWith(11)
    expect(warehouseSelect).toHaveBeenCalledOnce()
    expect(wrapper.get('[data-test="customer-picker"]').attributes('data-customer-id')).toBe('7')
    expect((wrapper.get('[data-test="return-date"]').element as HTMLInputElement).value).toBe(
      '2026-11-30',
    )
    expect(wrapper.get('[data-test="return-item"]').text()).toContain('全棉坯布')
    expect(wrapper.get('[data-test="return-item"]').text()).toContain('6.00')
    expect(wrapper.get('[data-test="return-item"]').text()).toContain('13.00%')
    expect(
      (wrapper.get('[data-test="return-item-quantity"]').element as HTMLInputElement).value,
    ).toBe('')
    expect(
      (wrapper.get('[data-test="return-item-unit-price"]').element as HTMLInputElement).value,
    ).toBe('25.00')
    expect(wrapper.get('[data-test="return-item-quantity"]').attributes('type')).toBe('digit')
    expect(wrapper.get('[data-test="return-item-unit-price"]').attributes('type')).toBe('digit')
    expect(wrapper.get('[data-test="sales-return-submit"]').attributes('disabled')).toBeDefined()
  })

  it('shows an explicit empty state when no source order item has shipped quantity', async () => {
    detail.mockResolvedValue({
      ...order,
      items: [{ ...order.items[0], shipped_quantity: '0.00' }],
    })
    const wrapper = mount(SalesReturnCreatePage, { global })
    await flushPromises()

    expect(wrapper.find('[data-test="return-item"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('salesReturns.noReturnableItems')
    expect(wrapper.get('[data-test="sales-return-submit"]').attributes('disabled')).toBeDefined()
  })

  it('disables submission when quantity exceeds shipped quantity rather than ordered quantity', async () => {
    const wrapper = mount(SalesReturnCreatePage, { global })
    await flushPromises()

    await wrapper.get('[data-test="return-warehouse"]').setValue('2')
    await wrapper.get('[data-test="return-reason-type"]').setValue('质量问题')
    await wrapper.get('[data-test="return-item-quantity"]').setValue('7')
    await flushPromises()

    expect(wrapper.get('[data-test="sales-return-submit"]').attributes('disabled')).toBeDefined()
    expect(createHeader).not.toHaveBeenCalled()
  })

  it('creates the header and source-taxed items before redirecting to the return detail', async () => {
    const wrapper = mount(SalesReturnCreatePage, { global })
    await flushPromises()

    await wrapper.get('[data-test="return-warehouse"]').setValue('2')
    await wrapper.get('[data-test="return-reason-type"]').setValue('质量问题')
    await wrapper.get('[data-test="return-item-quantity"]').setValue('4')
    await wrapper.get('[data-test="return-item-reason"]').setValue('商品破损')
    await flushPromises()
    await wrapper.get('[data-test="sales-return-submit"]').trigger('click')
    await flushPromises()

    expect(createHeader).toHaveBeenCalledWith({
      order_id: 11,
      customer_id: 7,
      return_date: '2026-11-30',
      warehouse_id: 2,
      reason_type: '质量问题',
    })
    expect(createItem).toHaveBeenCalledWith(31, {
      line_no: 1,
      product_id: 3,
      quantity: '4',
      unit_price: '25.00',
      tax_percent: '13.00',
      reason: '商品破损',
    })
    expect(redirectTo).toHaveBeenCalledWith({
      url: '/features/sales-returns/pages/detail/index?id=31',
    })
  })
})
