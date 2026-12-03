import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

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
  const showModal = vi.fn(
    (options: { success?: (result: { confirm: boolean; cancel: boolean }) => void }) => {
      options.success?.({ confirm: true, cancel: false })
    },
  )
  return {
    list: vi.fn(),
    detail: vi.fn(),
    unreadCount: vi.fn(),
    markRead: vi.fn(),
    remove: vi.fn(),
    announcementList: vi.fn(),
    announcementDetail: vi.fn(),
    navigateTo: vi.fn(),
    showToast: vi.fn(),
    showModal,
    on,
    off,
    emit,
    listeners,
    routeQuery: { kind: 'notification', id: '1' } as Record<string, string>,
    showHandlers: [] as Array<() => void>,
    hideHandlers: [] as Array<() => void>,
    unloadHandlers: [] as Array<() => void>,
    reachBottomHandlers: [] as Array<() => void>,
    pullDownHandlers: [] as Array<() => void>,
    stopPullDownRefresh: vi.fn(),
    session: { can: vi.fn((_permission: string | string[]) => true) },
  }
})

const {
  list,
  detail,
  unreadCount,
  markRead,
  remove,
  announcementList,
  announcementDetail,
  navigateTo,
  showToast,
  emit,
  listeners,
  routeQuery,
  showHandlers,
  hideHandlers,
  unloadHandlers,
  reachBottomHandlers,
  pullDownHandlers,
  stopPullDownRefresh,
  session,
} = harness

vi.mock('@dcloudio/uni-app', () => ({
  onLoad: (callback: (query: Record<string, string>) => void) => callback(harness.routeQuery),
  onShow: (callback: () => void) => harness.showHandlers.push(callback),
  onHide: (callback: () => void) => harness.hideHandlers.push(callback),
  onUnload: (callback: () => void) => harness.unloadHandlers.push(callback),
  onReachBottom: (callback: () => void) => harness.reachBottomHandlers.push(callback),
  onPullDownRefresh: (callback: () => void) => harness.pullDownHandlers.push(callback),
}))
vi.stubGlobal('uni', {
  navigateTo: harness.navigateTo,
  stopPullDownRefresh: harness.stopPullDownRefresh,
  $on: harness.on,
  $off: harness.off,
  $emit: harness.emit,
  showToast: harness.showToast,
  showModal: harness.showModal,
})
vi.mock('../../src/features/auth/stores/session', () => ({
  useSessionStore: () => harness.session,
}))
vi.mock('../../src/features/notifications/services/notifications', () => ({
  notificationService: {
    list: harness.list,
    detail: harness.detail,
    unreadCount: harness.unreadCount,
    markRead: harness.markRead,
    delete: harness.remove,
  },
}))
vi.mock('../../src/features/notifications/services/announcements', () => ({
  announcementService: { list: harness.announcementList, detail: harness.announcementDetail },
}))

import NotificationCenterPage from '../../src/features/notifications/pages/center/index.vue'
import NotificationDetailPage from '../../src/features/notifications/pages/detail/index.vue'
import NotificationListPage from '../../src/features/notifications/pages/list/index.vue'
import type { Notification, OaAnnouncement } from '../../src/features/notifications/types'

function notification(overrides: Partial<Notification> = {}): Notification {
  return {
    id: 1,
    user_id: 7,
    notification_type: 'INTERNAL',
    title: 'notice',
    content: 'body',
    priority: 'NORMAL',
    status: 'UNREAD',
    business_type: 'SALES_ORDER',
    business_id: 11,
    action_url: null,
    sender_id: null,
    sender_name: null,
    read_at: null,
    processed_at: null,
    created_at: '2026-11-30T10:00:00Z',
    updated_at: '2026-11-30T10:00:00Z',
    dedup_key: 'dedup-1',
    ...overrides,
  }
}

function announcement(overrides: Partial<OaAnnouncement> = {}): OaAnnouncement {
  return {
    id: 1,
    title: '公告标题',
    content: '<p>公告正文</p>',
    announcement_type: 'NOTICE',
    publish_date: '2026-11-30',
    effective_date: '2026-11-30',
    expiry_date: null,
    publisher_id: 3,
    status: 'PUBLISHED',
    is_top: true,
    attachments: null,
    remarks: null,
    visibility_scope: 'ALL',
    visible_scope_config: null,
    created_at: '2026-11-30T10:00:00Z',
    updated_at: '2026-11-30T10:00:00Z',
    ...overrides,
  }
}

const global = {
  stubs: {
    ListPageTemplate: {
      template: '<div><slot name="filter" /><slot /><slot name="footer" /></div>',
    },
    DetailPageTemplate: {
      template: '<div><slot /><slot name="footer" /></div>',
    },
    StateView: {
      props: ['status', 'message'],
      template: '<div><slot /></div>',
    },
    StatusTag: true,
    SafeRichText: {
      props: ['content'],
      template: '<div class="safe-rich-text">{{ content }}</div>',
    },
    WButton: { template: '<button><slot /></button>' },
    WSelect: {
      props: ['modelValue', 'options', 'label'],
      emits: ['update:modelValue'],
      template:
        '<select :value="modelValue" @change="$emit(\'update:modelValue\', $event.target.value)"><option v-for="option in options" :key="option.value" :value="option.value">{{ option.label }}</option></select>',
    },
  },
}
const globalWithStateView = { stubs: { ...global.stubs, StateView: false } }

function setQuery(query: Record<string, string>): void {
  Object.keys(routeQuery).forEach((key) => delete routeQuery[key])
  Object.assign(routeQuery, query)
}

describe('notification pages', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    setQuery({ kind: 'notification', id: '1' })
    showHandlers.length = 0
    hideHandlers.length = 0
    unloadHandlers.length = 0
    reachBottomHandlers.length = 0
    pullDownHandlers.length = 0
    listeners.clear()
    session.can.mockReturnValue(true)
    list.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 })
    detail.mockResolvedValue(notification({ status: 'READ' }))
    unreadCount.mockResolvedValue(0)
    markRead.mockResolvedValue(undefined)
    remove.mockResolvedValue(undefined)
    announcementList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 20 })
    announcementDetail.mockResolvedValue(announcement())
  })

  it('renders the center and navigates to the real detail route', async () => {
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(wrapper.text()).toContain('消息中心')
    expect(navigateTo).toHaveBeenCalledWith({
      url: '/features/notifications/pages/detail/index?kind=notification&id=1',
    })
  })

  it('hides the announcement tab without oa permission', async () => {
    session.can.mockReturnValue(false)
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(wrapper.text()).not.toContain('公告')
  })

  it('re-reads the center on pull-down refresh and stops the indicator', async () => {
    mount(NotificationCenterPage, { global })
    await flushPromises()
    const initialCalls = unreadCount.mock.calls.length
    expect(pullDownHandlers).toHaveLength(1)

    pullDownHandlers[0]?.()
    await flushPromises()

    expect(unreadCount.mock.calls.length).toBeGreaterThan(initialCalls)
    expect(stopPullDownRefresh).toHaveBeenCalledTimes(1)
  })

  it('stops the pull-down indicator when the center refresh fails', async () => {
    const wrapper = mount(NotificationCenterPage, { global: globalWithStateView })
    await flushPromises()
    unreadCount.mockRejectedValueOnce(new Error('network unavailable'))

    pullDownHandlers[0]?.()
    await flushPromises()

    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
    expect(stopPullDownRefresh).toHaveBeenCalledTimes(1)
  })

  it('stops the pull-down indicator when the no-permission refresh fails', async () => {
    session.can.mockReturnValue(false)
    const wrapper = mount(NotificationCenterPage, { global: globalWithStateView })
    await flushPromises()
    unreadCount.mockRejectedValueOnce(new Error('network unavailable'))

    pullDownHandlers[0]?.()
    await flushPromises()

    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
    expect(stopPullDownRefresh).toHaveBeenCalledTimes(1)
    expect(announcementList).not.toHaveBeenCalled()
  })

  it('does not request announcements without oa permission', async () => {
    session.can.mockImplementation(
      (permission: string | string[]) => permission !== 'oa-announcements:read',
    )
    list.mockResolvedValue({ items: [notification()], total: 1, page: 1, page_size: 10 })
    announcementList.mockRejectedValue(new Error('403 forbidden'))
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()

    expect(announcementList).not.toHaveBeenCalled()
    expect(wrapper.find('[data-test="notification-card"]').exists()).toBe(true)
    expect(wrapper.text()).not.toContain('公告')
  })

  it('keeps failed unread count unknown without oa permission and shows the real count after retry', async () => {
    session.can.mockImplementation(
      (permission: string | string[]) => permission !== 'oa-announcements:read',
    )
    unreadCount.mockRejectedValueOnce(new Error('network unavailable')).mockResolvedValue(6)
    const wrapper = mount(NotificationCenterPage, { global: globalWithStateView })
    await flushPromises()

    expect(wrapper.vm).toHaveProperty('unreadCount', null)
    expect(wrapper.find('[data-test="unread-badge"]').exists()).toBe(false)
    expect(wrapper.find('.state-view__retry').exists()).toBe(true)

    await wrapper.find('.state-view__retry').trigger('click')
    await flushPromises()

    expect(wrapper.find('[data-test="unread-badge"]').text()).toBe('6')
    expect(announcementList).not.toHaveBeenCalled()
  })

  it('clears the previous unread count when a later refresh fails without oa permission', async () => {
    session.can.mockImplementation(
      (permission: string | string[]) => permission !== 'oa-announcements:read',
    )
    unreadCount.mockResolvedValueOnce(5).mockRejectedValueOnce(new Error('network unavailable'))
    const wrapper = mount(NotificationCenterPage, { global: globalWithStateView })
    await flushPromises()
    expect(wrapper.find('[data-test="unread-badge"]').text()).toBe('5')

    showHandlers.forEach((callback) => callback())
    showHandlers.forEach((callback) => callback())
    await flushPromises()

    expect(wrapper.vm).toHaveProperty('unreadCount', null)
    expect(wrapper.find('[data-test="unread-badge"]').exists()).toBe(false)
    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
  })

  it('hides the unread badge after event readback fails without oa permission and restores the real count', async () => {
    session.can.mockImplementation(
      (permission: string | string[]) => permission !== 'oa-announcements:read',
    )
    unreadCount
      .mockResolvedValueOnce(4)
      .mockRejectedValueOnce(new Error('network unavailable'))
      .mockResolvedValueOnce(2)
      .mockResolvedValueOnce(0)
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(wrapper.find('[data-test="unread-badge"]').text()).toBe('4')

    emit('notifications:changed')
    await flushPromises()

    expect(wrapper.vm).toHaveProperty('unreadCount', null)
    expect(wrapper.find('[data-test="unread-badge"]').exists()).toBe(false)

    emit('notifications:changed')
    await flushPromises()
    expect(wrapper.find('[data-test="unread-badge"]').text()).toBe('2')

    emit('notifications:changed')
    await flushPromises()
    expect(wrapper.vm).toHaveProperty('unreadCount', 0)
    expect(wrapper.find('[data-test="unread-badge"]').exists()).toBe(false)
    expect(announcementList).not.toHaveBeenCalled()
  })

  it('renders real notification and announcement cards and switches tabs', async () => {
    list.mockResolvedValue({ items: [notification()], total: 1, page: 1, page_size: 10 })
    announcementList.mockResolvedValue({
      items: [announcement()],
      total: 1,
      page: 1,
      page_size: 10,
    })
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()

    expect(wrapper.find('[data-test="notification-card"]').text()).toContain('notice')
    expect(wrapper.find('[data-test="notification-card"]').text()).toContain('2026-11-30T10:00:00Z')
    expect(wrapper.find('[data-test="announcement-tab"]').exists()).toBe(true)

    await wrapper.find('[data-test="announcement-tab"]').trigger('click')
    await flushPromises()

    expect(wrapper.find('[data-test="announcement-card"]').text()).toContain('公告标题')
    expect(wrapper.find('[data-test="announcement-card"]').text()).toContain('公告正文')
  })

  it('marks read and deletes through services then reads the unread count back', async () => {
    list.mockResolvedValue({ items: [notification()], total: 1, page: 1, page_size: 10 })
    unreadCount.mockResolvedValueOnce(3).mockResolvedValue(1)
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(wrapper.text()).toContain('3')

    await wrapper.find('[data-test="notification-mark-read"]').trigger('click')
    await flushPromises()
    expect(markRead).toHaveBeenCalledWith(1)
    expect(unreadCount).toHaveBeenCalledTimes(2)

    await wrapper.find('[data-test="notification-delete"]').trigger('click')
    await flushPromises()
    expect(remove).toHaveBeenCalledWith(1)
    expect(unreadCount).toHaveBeenCalledTimes(3)
    expect(showToast).toHaveBeenCalled()
  })

  it('re-reads unread count when the notification changed event arrives', async () => {
    unreadCount.mockResolvedValueOnce(2).mockResolvedValue(1)
    const wrapper = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(wrapper.text()).toContain('2')

    emit('notifications:changed')
    await flushPromises()

    expect(unreadCount).toHaveBeenCalledTimes(2)
    expect(wrapper.text()).toContain('1')
  })

  it('does not use the detail snapshot status as the unread count', async () => {
    list.mockResolvedValue({ items: [notification()], total: 1, page: 1, page_size: 10 })
    unreadCount.mockResolvedValueOnce(2).mockResolvedValue(1)
    detail.mockResolvedValue(notification({ status: 'UNREAD' }))
    const center = mount(NotificationCenterPage, { global })
    await flushPromises()
    expect(center.text()).toContain('2')

    mount(NotificationDetailPage, { global })
    await flushPromises()
    await flushPromises()

    expect(detail).toHaveBeenCalledWith(1)
    expect(emit).toHaveBeenCalledWith('notifications:changed')
    expect(center.text()).toContain('1')
  })

  it('loads a notification page, appends on reach bottom and resets to page one on filter change', async () => {
    setQuery({ kind: 'notification' })
    list.mockResolvedValue({ items: [notification()], total: 2, page: 1, page_size: 1 })
    const wrapper = mount(NotificationListPage, { global })
    await flushPromises()

    expect(list).toHaveBeenCalledWith(expect.objectContaining({ page: 1, page_size: 10 }))
    expect(wrapper.find('[data-test="notification-card"]').exists()).toBe(true)

    reachBottomHandlers.at(-1)?.()
    await flushPromises()
    expect(list).toHaveBeenLastCalledWith(expect.objectContaining({ page: 2, page_size: 1 }))

    await wrapper.findAll('select')[0]?.setValue('UNREAD')
    await flushPromises()
    expect(list).toHaveBeenLastCalledWith(expect.objectContaining({ page: 1, status: 'UNREAD' }))
  })

  it('loads announcements on the announcement list route', async () => {
    setQuery({ kind: 'announcement' })
    announcementList.mockResolvedValue({
      items: [announcement()],
      total: 1,
      page: 1,
      page_size: 10,
    })
    const wrapper = mount(NotificationListPage, { global })
    await flushPromises()

    expect(announcementList).toHaveBeenCalled()
    expect(list).not.toHaveBeenCalled()
    expect(wrapper.find('[data-test="announcement-card"]').text()).toContain('公告标题')
  })

  it('loads a notification detail and emits the change event', async () => {
    const wrapper = mount(NotificationDetailPage, { global })
    await flushPromises()

    expect(detail).toHaveBeenCalledWith(1)
    expect(emit).toHaveBeenCalledWith('notifications:changed')
    expect(wrapper.find('[data-test="notification-detail"]').text()).toContain('notice')
  })

  it.each([
    ['/features/orders/pages/detail/index?id=7', true],
    ['/features/notifications/pages/detail/index?kind=notification&id=7', true],
    ['https://evil.example/path', false],
    ['//evil.example/path', false],
    ['/\\evil.example/path', false],
    ['javascript:alert(1)', false],
    ['/unknown/page', false],
    ['/features/orders/pages/detail/index/?id=7', false],
    ['/features/orders/pages/detail/index?redirect=https://evil.example', false],
    ['/features/orders/pages/detail/index?url=%2F%2Fevil.example', false],
    ['/features/orders/pages/detail/index?red%69rect=https://evil.example', false],
    ['/features/orders/pages/detail/index?id=7&page=../admin', false],
  ])('handles action_url %s (allowed=%s)', async (actionUrl, allowed) => {
    detail.mockResolvedValue(notification({ action_url: actionUrl }))
    const wrapper = mount(NotificationDetailPage, { global })
    await flushPromises()

    const link = wrapper.find('[data-test="notification-action"]')
    expect(link.exists()).toBe(allowed)
    if (allowed) {
      await link.trigger('click')
      expect(navigateTo).toHaveBeenCalledWith({ url: actionUrl })
    } else {
      expect(navigateTo).not.toHaveBeenCalled()
    }
  })

  it('renders an announcement detail through SafeRichText without emitting notification changes', async () => {
    setQuery({ kind: 'announcement', id: '2' })
    const wrapper = mount(NotificationDetailPage, { global })
    await flushPromises()

    expect(announcementDetail).toHaveBeenCalledWith(2)
    expect(detail).not.toHaveBeenCalled()
    expect(wrapper.find('.safe-rich-text').text()).toContain('公告正文')
    expect(emit).not.toHaveBeenCalled()
  })

  it('shows a retryable error when detail loading fails', async () => {
    detail.mockRejectedValueOnce(new Error('network unavailable'))
    const wrapper = mount(NotificationDetailPage, { global: globalWithStateView })
    await flushPromises()

    expect(wrapper.find('.state-view__retry').exists()).toBe(true)
    await wrapper.find('.state-view__retry').trigger('click')
    await flushPromises()

    expect(detail).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-test="notification-detail"]').exists()).toBe(true)
  })
})
