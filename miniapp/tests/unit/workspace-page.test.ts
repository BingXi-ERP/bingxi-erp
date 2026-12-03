import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { AppError } from '../../src/shared/api/response'
import WorkspacePage from '../../src/features/workspace/pages/index/index.vue'

const harness = vi.hoisted(() => {
  const listeners = new Map<string, Set<(...args: unknown[]) => void>>()
  const on = vi.fn((event: string, callback: (...args: unknown[]) => void) => {
    const callbacks = listeners.get(event) ?? new Set()
    callbacks.add(callback)
    listeners.set(event, callbacks)
  })
  const off = vi.fn((event: string, callback: (...args: unknown[]) => void) => {
    listeners.get(event)?.delete(callback)
  })
  const emit = vi.fn((event: string, ...args: unknown[]) => {
    listeners.get(event)?.forEach((callback) => callback(...args))
  })
  return {
    on,
    off,
    emit,
    listeners,
    unreadCount: vi.fn(),
    showHandlers: [] as Array<() => void>,
    unloadHandlers: [] as Array<() => void>,
  }
})

const { on, off, emit, unreadCount } = harness

vi.mock('@dcloudio/uni-app', () => ({
  onShow: (callback: () => void) => harness.showHandlers.push(callback),
  onUnload: (callback: () => void) => harness.unloadHandlers.push(callback),
}))

const { dashboard, navigateTo, reLaunch, session, switchTab } = vi.hoisted(() => {
  const session = {
    user: {
      id: 1,
      username: 'alice',
      email: null,
      role_id: 2,
      role_name: 'Sales',
      permissions: ['orders:read'],
      phone: null,
      department_id: null,
      department_name: null,
      is_totp_enabled: false,
      real_name: null,
      avatar: null,
      agreed_to_terms_at: null,
    },
    can: vi.fn((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.includes('orders:read')
    }),
    verify: vi.fn(),
  }
  const dashboard = {
    overview: vi.fn().mockResolvedValue({
      total_products: 12,
      total_warehouses: 2,
      total_orders: 34,
      total_sales: '12345.67',
      low_stock_count: 3,
      pending_orders: 4,
      monthly_sales: '2345.67',
      inventory_total: '890.5',
      inventory_weight_kg: '1234.25',
      customer_count: 56,
      today_orders: 7,
      fabric_count: 9,
    }),
  }
  return { dashboard, navigateTo: vi.fn(), reLaunch: vi.fn(), session, switchTab: vi.fn() }
})

vi.stubGlobal('uni', {
  navigateTo,
  reLaunch,
  switchTab,
  $on: on,
  $off: off,
  $emit: emit,
})
vi.mock('../../src/features/auth/stores/session', () => ({
  useSessionStore: () => session,
}))
vi.mock('../../src/features/notifications/services/notifications', () => ({
  notificationService: { unreadCount: harness.unreadCount },
}))
vi.mock('../../src/features/workspace/services/dashboard', () => ({
  dashboardService: dashboard,
}))

const global = {
  stubs: {
    'wd-button': {
      inheritAttrs: true,
      emits: ['click'],
      props: ['disabled', 'loading', 'type'],
      template:
        '<button :type="type" :disabled="disabled || loading" @click="$emit(\'click\', $event)"><slot /></button>',
    },
  },
}

describe('WorkspacePage', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    harness.listeners.clear()
    harness.showHandlers.length = 0
    harness.unloadHandlers.length = 0
    session.verify.mockResolvedValue('valid')
    unreadCount.mockResolvedValue(3)
  })

  it('shows the authenticated user and only permission-controlled entries', async () => {
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    expect(wrapper.text()).toContain('alice')
    expect(wrapper.find('[data-permission="orders:read"]').exists()).toBe(true)
    expect(wrapper.find('[data-permission="orders:create"]').exists()).toBe(false)
    expect(wrapper.find('.app-tab-bar__item').text()).not.toBe('')
  })

  it('renders real dashboard metrics after session verification', async () => {
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    expect(dashboard.overview).toHaveBeenCalledOnce()
    expect(wrapper.find('[data-test="metric-orders"]').text()).toContain('34')
    expect(wrapper.find('[data-test="metric-sales"]').text()).toContain('12345.67')
    expect(wrapper.find('[data-test="metric-customers"]').text()).toContain('56')
  })

  it('shows a retryable error when dashboard loading fails', async () => {
    dashboard.overview.mockRejectedValueOnce(new Error('network unavailable'))
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
    expect(wrapper.find('[data-test="metric-orders"]').exists()).toBe(false)

    await wrapper.find('.state-view__retry').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-test="metric-orders"]').exists()).toBe(true)
  })

  it('opens the workspace tab through the registered tab route', async () => {
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    await wrapper.find('.app-tab-bar__item').trigger('click')

    expect(switchTab).toHaveBeenCalledWith(
      expect.objectContaining({ url: '/features/workspace/pages/index/index' }),
    )
  })

  it('opens the notification center through the registered route with the real unread count', async () => {
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    expect(unreadCount).toHaveBeenCalledOnce()
    expect(wrapper.find('[data-test="workspace-unread-badge"]').text()).toContain('3')
    await wrapper.find('[data-test="workspace-notifications"]').trigger('click')

    expect(navigateTo).toHaveBeenCalledWith({
      url: '/features/notifications/pages/center/index',
    })
  })

  it('re-reads the unread count when notifications change', async () => {
    unreadCount.mockResolvedValueOnce(3).mockResolvedValue(7)
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    emit('notifications:changed')
    await flushPromises()

    expect(unreadCount).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-test="workspace-unread-badge"]').text()).toContain('7')
  })

  it('refreshes the unread count when the workspace is shown again', async () => {
    unreadCount.mockResolvedValueOnce(3).mockResolvedValue(5)
    mount(WorkspacePage, { global })
    await flushPromises()

    // 首次 onShow 紧随 onMounted，第二次出现才回读。
    harness.showHandlers.at(-1)?.()
    harness.showHandlers.at(-1)?.()
    await flushPromises()

    expect(unreadCount).toHaveBeenCalledTimes(2)
  })

  it('opens sales returns through the registered route when permitted', async () => {
    session.can.mockImplementation((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.includes('sales-returns:read')
    })
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    await wrapper.find('[data-permission="sales-returns:read"]').trigger('click')

    expect(navigateTo).toHaveBeenCalledWith({
      url: '/features/sales-returns/pages/list/index',
    })
  })

  it('shows the search entry only with a real derived search read key', async () => {
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()
    // 默认只授 orders:read，搜索入口必须不渲染。
    expect(wrapper.find('[data-test="workspace-search"]').exists()).toBe(false)

    session.can.mockImplementation((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.includes('products:read')
    })
    const permitted = mount(WorkspacePage, { global })
    await flushPromises()
    await permitted.find('[data-test="workspace-search"]').trigger('click')

    expect(navigateTo).toHaveBeenCalledWith({ url: '/features/search/pages/index/index' })
  })

  it('shows the data center entry only with a real data-center read key and opens its registered route', async () => {
    const denied = mount(WorkspacePage, { global })
    await flushPromises()
    expect(denied.find('[data-test="workspace-data-center"]').exists()).toBe(false)

    session.can.mockImplementation((permission: string | string[]) => {
      const required = Array.isArray(permission) ? permission : [permission]
      return required.includes('bi-analysis:read')
    })
    const permitted = mount(WorkspacePage, { global })
    await flushPromises()
    await permitted.find('[data-test="workspace-data-center"]').trigger('click')
    expect(navigateTo).toHaveBeenCalledWith({ url: '/features/data-center/pages/index/index' })
  })

  it.each([
    [
      '403 permission denial',
      () => new AppError({ code: 'FORBIDDEN', message: 'Forbidden', httpStatus: 403 }),
    ],
    ['network failure', () => new Error('network unavailable')],
  ])(
    'keeps the search entry reachable when the overview fails with %s',
    async (_label, failure) => {
      session.can.mockImplementation((permission: string | string[]) => {
        const required = Array.isArray(permission) ? permission : [permission]
        return required.includes('products:read')
      })
      dashboard.overview.mockRejectedValueOnce(failure())
      const wrapper = mount(WorkspacePage, { global })
      await flushPromises()

      // 概览失败只影响指标槽：用户信息与搜索入口都必须仍在，且错误仍可见可重试。
      expect(wrapper.find('[data-test="metric-orders"]').exists()).toBe(false)
      expect(wrapper.find('.state-view__retry').exists()).toBe(true)
      expect(wrapper.find('[data-test="workspace-user"]').text()).toContain('alice')
      await wrapper.find('[data-test="workspace-search"]').trigger('click')
      expect(navigateTo).toHaveBeenCalledWith({ url: '/features/search/pages/index/index' })
    },
  )

  it.each(['none', 'invalid'] as const)(
    'returns to login when session verification is %s',
    async (result) => {
      session.verify.mockResolvedValue(result)
      const wrapper = mount(WorkspacePage, { global })
      await flushPromises()

      expect(reLaunch).toHaveBeenCalledWith({ url: '/pages/login/index' })
      expect(wrapper.find('[data-permission="orders:read"]').exists()).toBe(false)
    },
  )

  it('shows a retryable error when verification rejects', async () => {
    session.verify.mockRejectedValue(new Error('network unavailable'))
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
    expect(wrapper.find('[data-permission="orders:read"]').exists()).toBe(false)
    expect(reLaunch).not.toHaveBeenCalled()
  })

  it('shows a retryable error when verification cannot complete', async () => {
    session.verify.mockResolvedValue('error')
    const wrapper = mount(WorkspacePage, { global })
    await flushPromises()

    const retry = wrapper.find('.state-view__retry')
    expect(retry.exists()).toBe(true)
    expect(wrapper.find('[data-test="workspace-user"]').exists()).toBe(false)

    session.verify.mockResolvedValue('valid')
    await retry.trigger('click')
    await flushPromises()

    expect(session.verify).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-test="workspace-user"]').exists()).toBe(true)
  })
})
