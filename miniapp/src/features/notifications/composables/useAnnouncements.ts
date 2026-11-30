import { computed, reactive, ref, shallowRef } from 'vue'
import { logger } from '../../../shared/api/logger'
import { isAppError } from '../../../shared/api/response'
import { t } from '../../../shared/i18n'
import { mergeUniqueById, normalizePageQuery } from '../../../shared/trade'
import { announcementService } from '../services/announcements'
import type { AnnouncementListQuery, OaAnnouncement } from '../types'
import type { FeedStatus } from './useNotifications'

/**
 * 公告列表状态源（读者视角，仅 PUBLISHED/ARCHIVED 可见面）。
 * 与 useNotifications 同一失败口径：错误置位不清数据，禁止假空态。
 */
export function useAnnouncements() {
  const items = shallowRef<OaAnnouncement[]>([])
  const total = ref(0)
  const page = ref(1)
  const pageSize = ref(10)
  const status = ref<FeedStatus>('loading')
  const message = ref('')
  const filters = reactive<Omit<AnnouncementListQuery, 'page' | 'page_size'>>({})
  let requestVersion = 0
  const loading = computed(() => status.value === 'loading')
  const hasMore = computed(() => page.value * pageSize.value < total.value)

  async function load() {
    const version = ++requestVersion
    status.value = 'loading'
    message.value = ''
    try {
      const query = normalizePageQuery({ page: 1, page_size: pageSize.value })
      const result = await announcementService.list({ ...filters, ...query })
      if (version !== requestVersion) return
      items.value = result.items
      total.value = result.total
      page.value = result.page
      pageSize.value = result.page_size
      status.value = result.items.length === 0 ? 'empty' : 'success'
      logger.info('announcements.loaded', { total: result.total, page: result.page })
    } catch (error) {
      logger.error('announcements.load_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      if (version !== requestVersion) return
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('announcements.loadFailed')
    }
  }

  async function loadMore() {
    if (loading.value || !hasMore.value) return
    const version = ++requestVersion
    status.value = 'loading'
    message.value = ''
    try {
      const query = normalizePageQuery({ page: page.value + 1, page_size: pageSize.value })
      const result = await announcementService.list({ ...filters, ...query })
      if (version !== requestVersion) return
      items.value = mergeUniqueById(items.value, result.items)
      total.value = result.total
      page.value = result.page
      pageSize.value = result.page_size
      status.value = 'success'
      logger.info('announcements.page_appended', { page: result.page, total: result.total })
    } catch (error) {
      logger.error('announcements.load_more_failed', {
        code: isAppError(error) ? error.code : 'UNKNOWN_ERROR',
      })
      if (version !== requestVersion) return
      status.value = 'error'
      message.value = isAppError(error) ? error.message : t('announcements.loadFailed')
    }
  }

  return {
    items,
    total,
    page,
    pageSize,
    status,
    message,
    filters,
    loading,
    hasMore,
    load,
    loadMore,
  }
}
