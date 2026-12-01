import { beforeEach, describe, expect, it, vi } from 'vitest'

const { list, markRead, deleteNotification, announcementList, unreadCount } = vi.hoisted(() => ({
  list: vi.fn(),
  markRead: vi.fn(),
  deleteNotification: vi.fn(),
  announcementList: vi.fn(),
  unreadCount: vi.fn(),
}))
vi.mock('../../src/features/notifications/services/notifications', () => ({
  notificationService: { list, markRead, delete: deleteNotification, unreadCount },
}))
vi.mock('../../src/features/notifications/services/announcements', () => ({
  announcementService: { list: announcementList },
}))

import { useNotifications } from '../../src/features/notifications/composables/useNotifications'
import { useAnnouncements } from '../../src/features/notifications/composables/useAnnouncements'
import { useNotificationCenter } from '../../src/features/notifications/composables/useNotificationCenter'
import { logger } from '../../src/shared/api/logger'
import { AppError } from '../../src/shared/api/response'
import type { OaAnnouncement } from '../../src/features/notifications/types'

beforeEach(() => {
  vi.resetAllMocks()
  vi.spyOn(logger, 'info').mockImplementation(() => undefined)
  vi.spyOn(logger, 'error').mockImplementation(() => undefined)
})

const unread = {
  id: 1,
  user_id: 2,
  notification_type: 'SYSTEM',
  title: 'title-1',
  content: 'content',
  priority: 'NORMAL',
  status: 'UNREAD',
  business_type: null,
  business_id: null,
  action_url: null,
  sender_id: null,
  sender_name: null,
  read_at: null,
  processed_at: null,
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
  dedup_key: null,
} as const

const readItem = { ...unread, id: 2, status: 'READ', title: 'title-2' }

describe('useNotifications', () => {
  beforeEach(() => {
    list.mockReset()
    markRead.mockReset()
    deleteNotification.mockReset()
  })

  it('loads the first page and total', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    const state = useNotifications()

    await state.load()

    expect(state.items.value).toEqual([unread])
    expect(state.total.value).toBe(1)
    expect(state.status.value).toBe('success')
    expect(list).toHaveBeenCalledWith({ page: 1, page_size: 10 })
  })

  it('keeps loaded items on a failed reload instead of faking an empty state', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    const state = useNotifications()
    await state.load()

    list.mockRejectedValue(new Error('boom'))
    await state.load()

    expect(state.status.value).toBe('error')
    expect(state.message.value).toBe('消息加载失败，请重试')
    expect(state.items.value).toEqual([unread])
  })

  it('merges pages without duplicate ids', async () => {
    list
      .mockResolvedValueOnce({ items: [unread], total: 2, page: 1, page_size: 1 })
      .mockResolvedValueOnce({ items: [unread, readItem], total: 2, page: 2, page_size: 1 })
    const state = useNotifications()

    await state.load()
    await state.loadMore()

    expect(state.items.value).toEqual([unread, readItem])
    expect(state.page.value).toBe(2)
    expect(state.hasMore.value).toBe(false)
  })

  it('stops pagination locally once the last page is reached', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    const state = useNotifications()
    await state.load()

    await state.loadMore()

    expect(list).toHaveBeenCalledTimes(1)
  })

  it('applies the read flag locally after a successful markRead', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    markRead.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()

    const ok = await state.markRead(1)

    expect(ok).toBe(true)
    expect(markRead).toHaveBeenCalledWith(1)
    expect(state.items.value[0]?.status).toBe('READ')
  })

  it('surfaces markRead failure without touching the list', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    markRead.mockRejectedValue(new Error('boom'))
    const state = useNotifications()
    await state.load()

    const ok = await state.markRead(1)

    expect(ok).toBe(false)
    expect(state.items.value[0]?.status).toBe('UNREAD')
    expect(state.message.value).toBe('操作失败，请重试')
  })

  it('drops the removed notification and decrements the total', async () => {
    list.mockResolvedValue({ items: [unread, readItem], total: 2, page: 1, page_size: 10 })
    deleteNotification.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()

    const ok = await state.remove(1)

    expect(ok).toBe(true)
    expect(deleteNotification).toHaveBeenCalledWith(1)
    expect(state.items.value).toEqual([readItem])
    expect(state.total.value).toBe(1)
    expect(state.status.value).toBe('success')
  })

  it('reports the empty state when the last notification is removed', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    deleteNotification.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()

    await state.remove(1)

    expect(state.items.value).toEqual([])
    expect(state.total.value).toBe(0)
    expect(state.status.value).toBe('empty')
  })

  it('never downgrades a processed notification to read', async () => {
    const processed = { ...unread, status: 'PROCESSED', processed_at: '2026-11-30T01:00:00Z' }
    list.mockResolvedValue({ items: [processed], total: 1, page: 1, page_size: 10 })
    markRead.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()
    await state.markRead(1)
    expect(state.items.value).toEqual([processed])
  })

  it('exposes action failures as error status with an explicit error log', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    const state = useNotifications()
    await state.load()
    markRead.mockRejectedValue(new AppError({ code: 'FORBIDDEN', message: 'not allowed' }))
    expect(await state.markRead(1)).toBe(false)
    expect(state.status.value).toBe('error')
    expect(state.message.value).toBe('not allowed')
    expect(logger.error).toHaveBeenCalledWith('notifications.mark_read_failed', {
      id: 1,
      code: 'FORBIDDEN',
    })
    markRead.mockResolvedValue(undefined)
    expect(await state.markRead(1)).toBe(true)
    expect(state.message.value).toBe('')
    expect(state.status.value).toBe('success')
  })

  it('retains page and items on failed loadMore and clears the error on retry', async () => {
    list.mockResolvedValueOnce({ items: [unread], total: 2, page: 1, page_size: 1 })
    const state = useNotifications()
    await state.load()
    list.mockRejectedValueOnce(new Error('offline'))
    await state.loadMore()
    expect(state.page.value).toBe(1)
    expect(state.items.value).toEqual([unread])
    expect(state.status.value).toBe('error')
    expect(logger.error).toHaveBeenCalledWith('notifications.load_more_failed', {
      code: 'UNKNOWN_ERROR',
    })
    list.mockResolvedValueOnce({ items: [readItem], total: 2, page: 2, page_size: 1 })
    await state.loadMore()
    expect(state.status.value).toBe('success')
    expect(state.message.value).toBe('')
    expect(state.items.value).toEqual([unread, readItem])
  })

  it('removes a newly read row from an unread-only feed', async () => {
    list.mockResolvedValueOnce({ items: [unread], total: 1, page: 1, page_size: 10 })
    markRead.mockResolvedValue(undefined)
    const state = useNotifications()
    state.filters.status = 'UNREAD'
    await state.load()
    await state.markRead(1)
    expect(state.items.value).toEqual([])
    expect(state.total.value).toBe(0)
    expect(state.status.value).toBe('empty')
  })

  it('reloads pagination after deletion so shifted rows are not skipped', async () => {
    list
      .mockResolvedValueOnce({ items: [unread], total: 2, page: 1, page_size: 1 })
      .mockResolvedValueOnce({ items: [readItem], total: 1, page: 1, page_size: 1 })
    deleteNotification.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()
    expect(await state.remove(1)).toBe(true)
    expect(state.items.value).toEqual([readItem])
    expect(state.total.value).toBe(1)
    expect(state.hasMore.value).toBe(false)
    expect(state.status.value).toBe('success')
  })

  it('keeps a successful deletion visible even when refreshing the shifted page fails', async () => {
    list.mockResolvedValueOnce({ items: [unread], total: 2, page: 1, page_size: 1 })
    deleteNotification.mockResolvedValue(undefined)
    const state = useNotifications()
    await state.load()
    list.mockRejectedValueOnce(new Error('offline'))
    expect(await state.remove(1)).toBe(true)
    expect(state.items.value).toEqual([])
    expect(state.total.value).toBe(1)
    expect(state.status.value).toBe('error')
    expect(logger.error).toHaveBeenCalledWith('notifications.load_failed', {
      code: 'UNKNOWN_ERROR',
    })
  })

  it.each(['markRead', 'remove'] as const)(
    'does not undo %s with an in-flight stale reload',
    async (action) => {
      list.mockResolvedValueOnce({ items: [unread], total: 1, page: 1, page_size: 10 })
      markRead.mockResolvedValue(undefined)
      deleteNotification.mockResolvedValue(undefined)
      const state = useNotifications()
      await state.load()
      const pending = deferred<unknown>()
      list.mockReturnValueOnce(pending.promise)
      const reload = state.load()
      await state[action](1)
      pending.resolve({ items: [unread], total: 1, page: 1, page_size: 10 })
      await reload
      expect(state.items.value).toEqual(action === 'remove' ? [] : [{ ...unread, status: 'READ' }])
      expect(state.status.value).toBe(action === 'remove' ? 'empty' : 'success')
    },
  )

  it('keeps the list intact when delete fails', async () => {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    deleteNotification.mockRejectedValue(new Error('boom'))
    const state = useNotifications()
    await state.load()

    const ok = await state.remove(1)

    expect(ok).toBe(false)
    expect(state.items.value).toEqual([unread])
    expect(state.total.value).toBe(1)
    expect(state.status.value).toBe('error')
    expect(logger.error).toHaveBeenCalledWith('notifications.remove_failed', {
      id: 1,
      code: 'UNKNOWN_ERROR',
    })
  })
})

const announcement: OaAnnouncement = {
  id: 3,
  title: 'announcement',
  content: 'content',
  announcement_type: 'NOTICE',
  publish_date: '2026-11-30',
  effective_date: '2026-11-30',
  expiry_date: null,
  publisher_id: 2,
  status: 'PUBLISHED',
  is_top: true,
  attachments: [{ name: 'plan.pdf', url: '/files/plan.pdf' }],
  remarks: null,
  visibility_scope: 'ALL',
  visible_scope_config: null,
  created_at: '2026-11-30T00:00:00Z',
  updated_at: '2026-11-30T00:00:00Z',
}

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: Error) => void
  const promise = new Promise<T>((accept, fail) => {
    resolve = accept
    reject = fail
  })
  return { promise, resolve, reject }
}

describe.each(['notifications', 'announcements'] as const)('%s request ordering', (feed) => {
  it('ignores an older response that arrives after a newer reload', async () => {
    const request = feed === 'notifications' ? list : announcementList
    const state = feed === 'notifications' ? useNotifications() : useAnnouncements()
    const oldPage = deferred<unknown>()
    request
      .mockReturnValueOnce(oldPage.promise)
      .mockResolvedValueOnce({ items: [], total: 0, page: 1, page_size: 10 })
    const firstLoad = state.load()
    await state.load()
    oldPage.resolve({
      items: [feed === 'notifications' ? unread : announcement],
      total: 1,
      page: 1,
      page_size: 10,
    })
    await firstLoad
    expect(state.items.value).toEqual([])
    expect(state.total.value).toBe(0)
    expect(state.status.value).toBe('empty')
  })

  it('logs a stale request failure without replacing newer successful state', async () => {
    const request = feed === 'notifications' ? list : announcementList
    const state = feed === 'notifications' ? useNotifications() : useAnnouncements()
    let reject!: (error: Error) => void
    const oldPage = new Promise((_, fail) => {
      reject = fail
    })
    request
      .mockReturnValueOnce(oldPage)
      .mockResolvedValueOnce({ items: [], total: 0, page: 1, page_size: 10 })
    const firstLoad = state.load()
    await state.load()
    reject(new Error('offline'))
    await firstLoad
    expect(state.status.value).toBe('empty')
    expect(state.message.value).toBe('')
    expect(logger.error).toHaveBeenCalledWith(`${feed}.load_failed`, { code: 'UNKNOWN_ERROR' })
  })
})

describe('useAnnouncements', () => {
  it('loads filters, merges pages, and stops at the last page', async () => {
    announcementList
      .mockResolvedValueOnce({ items: [announcement], total: 2, page: 1, page_size: 1 })
      .mockResolvedValueOnce({
        items: [
          { ...announcement, title: 'updated' },
          { ...announcement, id: 4 },
        ],
        total: 2,
        page: 2,
        page_size: 1,
      })
    const state = useAnnouncements()
    state.filters.announcement_type = 'NOTICE'
    await state.load()
    expect(announcementList).toHaveBeenCalledWith({
      page: 1,
      page_size: 10,
      announcement_type: 'NOTICE',
    })
    await state.loadMore()
    expect(state.items.value.map((item) => item.id)).toEqual([3, 4])
    expect(state.items.value[0]?.title).toBe('updated')
    expect(state.page.value).toBe(2)
    expect(state.hasMore.value).toBe(false)
    await state.loadMore()
    expect(announcementList).toHaveBeenCalledTimes(2)
  })

  it('retains data and metadata on reload failure and logs the failure', async () => {
    announcementList.mockResolvedValueOnce({
      items: [announcement],
      total: 2,
      page: 1,
      page_size: 1,
    })
    const state = useAnnouncements()
    await state.load()
    announcementList.mockRejectedValueOnce(new Error('offline'))
    await state.load()
    expect(state.items.value).toEqual([announcement])
    expect(state.total.value).toBe(2)
    expect(state.page.value).toBe(1)
    expect(state.status.value).toBe('error')
    expect(state.message.value).toBe('公告加载失败，请重试')
    expect(logger.error).toHaveBeenCalledWith('announcements.load_failed', {
      code: 'UNKNOWN_ERROR',
    })
  })

  it('preserves the page on loadMore failure and clears errors on a successful retry', async () => {
    announcementList.mockResolvedValueOnce({
      items: [announcement],
      total: 2,
      page: 1,
      page_size: 1,
    })
    const state = useAnnouncements()
    await state.load()
    announcementList.mockRejectedValueOnce(
      new AppError({ code: 'FORBIDDEN', message: 'not allowed' }),
    )
    await state.loadMore()
    expect(state.items.value).toEqual([announcement])
    expect(state.page.value).toBe(1)
    expect(state.message.value).toBe('not allowed')
    expect(logger.error).toHaveBeenCalledWith('announcements.load_more_failed', {
      code: 'FORBIDDEN',
    })
    announcementList.mockResolvedValueOnce({
      items: [{ ...announcement, id: 4 }],
      total: 2,
      page: 2,
      page_size: 1,
    })
    await state.loadMore()
    expect(state.status.value).toBe('success')
    expect(state.message.value).toBe('')
  })

  it('does not fetch duplicate pages while a page request is pending', async () => {
    const pending = deferred<{
      items: OaAnnouncement[]
      total: number
      page: number
      page_size: number
    }>()
    announcementList.mockReturnValueOnce(pending.promise)
    const state = useAnnouncements()
    const loading = state.load()
    expect(state.loading.value).toBe(true)
    await state.loadMore()
    expect(announcementList).toHaveBeenCalledTimes(1)
    pending.resolve({ items: [], total: 0, page: 1, page_size: 10 })
    await loading
    expect(state.status.value).toBe('empty')
    expect(state.loading.value).toBe(false)
  })
})

describe('useNotificationCenter', () => {
  function successResponses() {
    list.mockResolvedValue({ items: [unread], total: 1, page: 1, page_size: 10 })
    announcementList.mockResolvedValue({ items: [announcement], total: 1, page: 1, page_size: 10 })
    unreadCount.mockResolvedValue(7)
  }

  it('starts all three reads in parallel and stays loading until all settle', async () => {
    const count = deferred<number>()
    successResponses()
    unreadCount.mockReturnValueOnce(count.promise)
    const state = useNotificationCenter()
    const loading = state.refresh()
    expect(list).toHaveBeenCalledTimes(1)
    expect(announcementList).toHaveBeenCalledTimes(1)
    expect(unreadCount).toHaveBeenCalledTimes(1)
    expect(state.status.value).toBe('loading')
    count.resolve(7)
    await loading
    expect(state.unreadCount.value).toBe(7)
    expect(state.notifications.items.value).toEqual([unread])
    expect(state.announcements.items.value).toEqual([announcement])
    expect(state.status.value).toBe('success')
  })

  it.each(['count', 'notifications', 'announcements'])(
    'surfaces a %s channel failure without erasing loaded data',
    async (channel) => {
      successResponses()
      const state = useNotificationCenter()
      await state.refresh()
      const failingRead =
        channel === 'count' ? unreadCount : channel === 'notifications' ? list : announcementList
      failingRead.mockRejectedValueOnce(new AppError({ code: 'FORBIDDEN', message: 'not allowed' }))
      await state.refresh()
      expect(state.status.value).toBe('error')
      expect(state.message.value).toBe('not allowed')
      expect(state.unreadCount.value).toBe(7)
      expect(state.notifications.items.value).toEqual([unread])
      expect(state.announcements.items.value).toEqual([announcement])
      expect(logger.error).toHaveBeenCalledWith(
        'notification_center.refresh_failed',
        expect.any(Object),
      )
    },
  )

  it('uses empty only for a successful empty response', async () => {
    list.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 10 })
    announcementList.mockResolvedValue({ items: [], total: 0, page: 1, page_size: 10 })
    unreadCount.mockResolvedValue(0)
    const state = useNotificationCenter()
    await state.refresh()
    expect(state.status.value).toBe('empty')
    expect(state.message.value).toBe('')
  })

  describe.each([
    ['refresh', 'refresh'],
    ['refresh', 'onNotificationChanged'],
    ['onNotificationChanged', 'refresh'],
    ['onNotificationChanged', 'onNotificationChanged'],
  ] as const)('%s followed by %s', (olderAction, newerAction) => {
    it.each([
      { olderFails: false, newerFails: false },
      { olderFails: false, newerFails: true },
      { olderFails: true, newerFails: false },
    ])(
      'ignores stale count/state writes (olderFails=$olderFails, newerFails=$newerFails)',
      async ({ olderFails, newerFails }) => {
        successResponses()
        const state = useNotificationCenter()
        await state.refresh()
        const oldCount = deferred<number>()
        unreadCount.mockReturnValueOnce(oldCount.promise)
        const older = state[olderAction]()
        if (newerFails) {
          unreadCount.mockRejectedValueOnce(
            new AppError({ code: 'FORBIDDEN', message: 'newer failure' }),
          )
        } else {
          unreadCount.mockResolvedValueOnce(3)
        }
        await state[newerAction]()

        const expectLatestState = () => {
          expect(state.unreadCount.value).toBe(newerFails ? 7 : 3)
          expect(state.status.value).toBe(newerFails ? 'error' : 'success')
          expect(state.message.value).toBe(newerFails ? 'newer failure' : '')
        }
        expectLatestState()
        if (olderFails) {
          oldCount.reject(new AppError({ code: 'NETWORK_ERROR', message: 'older failure' }))
        } else {
          oldCount.resolve(9)
        }
        await older

        expectLatestState()
        if (olderFails) {
          expect(logger.error).toHaveBeenCalledWith('notifications.unread_count_failed', {
            code: 'NETWORK_ERROR',
          })
        }
      },
    )
  })

  it('does not let an older refresh finish the aggregate while newer feeds are pending', async () => {
    successResponses()
    const state = useNotificationCenter()
    await state.refresh()
    const oldCount = deferred<number>()
    unreadCount.mockReturnValueOnce(oldCount.promise)
    const older = state.refresh()
    const newNotifications = deferred<unknown>()
    const newAnnouncements = deferred<unknown>()
    list.mockReturnValueOnce(newNotifications.promise)
    announcementList.mockReturnValueOnce(newAnnouncements.promise)
    unreadCount.mockResolvedValueOnce(3)
    const newer = state.refresh()

    oldCount.resolve(9)
    await older
    expect(state.status.value).toBe('loading')
    expect(state.message.value).toBe('')
    expect(state.unreadCount.value).toBe(3)

    newNotifications.resolve({ items: [], total: 0, page: 1, page_size: 10 })
    newAnnouncements.resolve({ items: [], total: 0, page: 1, page_size: 10 })
    await newer
    expect(state.status.value).toBe('empty')
    expect(state.message.value).toBe('')
    expect(state.unreadCount.value).toBe(3)
  })

  it('finishes aggregation after a count-only update supersedes a refresh with pending feeds', async () => {
    successResponses()
    const notifications = deferred<unknown>()
    const announcements = deferred<unknown>()
    list.mockReturnValueOnce(notifications.promise)
    announcementList.mockReturnValueOnce(announcements.promise)
    const state = useNotificationCenter()
    const refresh = state.refresh()
    unreadCount.mockResolvedValueOnce(3)
    const changed = state.onNotificationChanged()
    await vi.waitFor(() => expect(state.unreadCount.value).toBe(3))
    expect(state.status.value).toBe('loading')

    notifications.resolve({ items: [unread], total: 1, page: 1, page_size: 10 })
    announcements.resolve({ items: [announcement], total: 1, page: 1, page_size: 10 })
    await Promise.all([refresh, changed])

    expect(state.unreadCount.value).toBe(3)
    expect(state.status.value).toBe('success')
    expect(state.message.value).toBe('')
  })

  it('re-reads the server count after changes and recovers after retry', async () => {
    successResponses()
    const state = useNotificationCenter()
    await state.refresh()
    unreadCount.mockRejectedValueOnce(new Error('offline'))
    await state.onNotificationChanged()
    expect(state.status.value).toBe('error')
    expect(state.unreadCount.value).toBe(7)
    expect(logger.error).toHaveBeenCalledWith('notifications.unread_count_failed', {
      code: 'UNKNOWN_ERROR',
    })
    unreadCount.mockResolvedValueOnce(3)
    await state.onNotificationChanged()
    expect(state.unreadCount.value).toBe(3)
    expect(state.status.value).toBe('success')
    expect(state.message.value).toBe('')
  })
})
