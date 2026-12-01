import { computed, getCurrentScope, onScopeDispose, ref } from 'vue'
import { logger } from '../../../shared/api/logger'
import { AppError, isAppError } from '../../../shared/api/response'
import { t, type MessageKey } from '../../../shared/i18n'
import { searchService } from '../services/search'
import { SEARCH_TYPES, searchRouteSchema, type SearchEntry, type SearchRoute } from '../types'

type ViewStatus = 'loading' | 'empty' | 'error' | 'success'
type CanRead = (permission: string | string[]) => boolean

function errorText(cause: unknown, key: MessageKey): string {
  return isAppError(cause) ? `${cause.message} (${cause.code})` : t(key)
}
function logError(event: string, cause: unknown): void {
  logger.error(event, {
    code: isAppError(cause) ? cause.code : 'UNKNOWN_ERROR',
    traceId: isAppError(cause) ? cause.traceId : undefined,
  })
}

/**
 * 结果页 onLoad 拿到的是**未解码**的原始查询串：搜索页用 encodeURIComponent 写入关键词，
 * 这里必须还原一次，否则中文与空格会以 `%E5%9D%AF%E5%B8%83%20...` 编码串直接进搜索请求。
 * 非法编码（`%`、`%E5%`、`%ZZ`）显式失败：留痕后返回 ok:false，由调用方按无效查询处理，
 * 不静默回退成原文继续查——那会把一段乱码当成用户关键词发给后端。
 * 不抛异常：onLoad 是同步入口，抛错只会变成一条无人接的未捕获异常，页面停在空白态。
 */
export function decodeRouteKeyword(raw: unknown): { ok: true; keyword: string } | { ok: false } {
  if (typeof raw !== 'string') return { ok: true, keyword: '' }
  try {
    return { ok: true, keyword: decodeURIComponent(raw) }
  } catch {
    logger.warn('search.query_decode_failed', {
      code: 'VALIDATION_ERROR',
      reason: 'INVALID_ENCODING',
    })
    return { ok: false }
  }
}

export function useSearch(can: CanRead) {
  const allowedTypes = computed(() => SEARCH_TYPES.filter((type) => can(type.permission)))
  const entries = ref<SearchEntry[]>([])
  const total = ref(0)
  const from = ref(0)
  const size = ref(20)
  const status = ref<ViewStatus>('success')
  const message = ref('')
  const inputErrorKey = ref<MessageKey>()
  const actionError = ref('')
  const opening = ref(false)
  const docStatus = ref<ViewStatus>('loading')
  const docMessage = ref('')
  const docRows = ref<Array<{ label: string; value: string }>>([])
  const lastQuery = ref<(SearchRoute & { from: number; size: number }) | null>(null)
  let requestSequence = 0
  let docSequence = 0
  let disposed = false
  if (getCurrentScope())
    onScopeDispose(() => {
      disposed = true
      requestSequence += 1
      docSequence += 1
    })

  function validateRoute(input: unknown): SearchRoute {
    const parsed = searchRouteSchema.safeParse(input)
    if (!parsed.success) {
      throw new AppError({ code: 'VALIDATION_ERROR', message: t('search.invalidQuery') })
    }
    const definition = SEARCH_TYPES.find((type) => type.value === parsed.data.type)
    if (!definition || !can(definition.permission)) {
      throw new AppError({ code: 'FORBIDDEN', message: t('search.forbidden'), httpStatus: 403 })
    }
    return parsed.data
  }

  function navigate(url: string): void {
    try {
      uni.navigateTo({
        url,
        success: () => logger.info('search.navigation_succeeded'),
        fail: () => {
          if (disposed) return
          actionError.value = t('search.navigationFailed')
          logger.error('search.navigation_failed')
        },
      })
    } catch (cause) {
      actionError.value = t('search.navigationFailed')
      logError('search.navigation_failed', cause)
    }
  }

  function openResults(input: unknown): void {
    inputErrorKey.value = undefined
    actionError.value = ''
    try {
      const query = validateRoute(input)
      navigate(
        `/features/search/pages/result/index?type=${query.type}&keyword=${encodeURIComponent(query.keyword)}`,
      )
    } catch (cause) {
      inputErrorKey.value =
        isAppError(cause) && cause.code === 'FORBIDDEN' ? 'search.forbidden' : 'search.invalidQuery'
      logError('search.query_rejected', cause)
    }
  }

  async function load(input: unknown, offset = 0, limit = 20): Promise<void> {
    const sequence = ++requestSequence
    status.value = 'loading'
    message.value = ''
    actionError.value = ''
    inputErrorKey.value = undefined
    let route: SearchRoute
    try {
      route = validateRoute(input)
      if (
        !Number.isSafeInteger(offset) ||
        offset < 0 ||
        !Number.isSafeInteger(limit) ||
        limit < 1
      ) {
        throw new AppError({ code: 'VALIDATION_ERROR', message: t('search.invalidQuery') })
      }
    } catch (cause) {
      lastQuery.value = null
      status.value = 'error'
      message.value = errorText(cause, 'search.invalidQuery')
      logError('search.query_rejected', cause)
      return
    }
    const query = { keyword: route.keyword, from: offset, size: limit }
    lastQuery.value = { ...route, from: offset, size: limit }
    from.value = offset
    size.value = limit
    try {
      let nextEntries: SearchEntry[]
      let nextTotal: number
      if (route.type === 'products') {
        const result = await searchService.products(query)
        nextTotal = result.total
        nextEntries = result.items.map((hit) => ({
          key: `products-${hit.id}`,
          title: hit.name,
          subtitle: hit.code,
          reference: { type: 'products', id: hit.id },
        }))
      } else if (route.type === 'customers') {
        const result = await searchService.customers(query)
        nextTotal = result.total
        nextEntries = result.items.map((hit) => ({
          key: `customers-${hit.id}`,
          title: hit.name,
          subtitle: hit.code,
          reference: { type: 'customers', id: hit.id },
        }))
      } else {
        const result = await searchService.salesOrders(query)
        nextTotal = result.total
        nextEntries = result.items.map((hit) => ({
          key: `sales-orders-${hit.order_no}`,
          title: hit.order_no,
          subtitle: hit.customer_name,
          reference: { type: 'sales-orders', order_no: hit.order_no },
        }))
      }
      if (disposed || sequence !== requestSequence) return
      entries.value = nextEntries
      total.value = nextTotal
      status.value = nextEntries.length === 0 ? 'empty' : 'success'
      message.value = nextEntries.length === 0 ? t('search.empty') : ''
      logger.info('search.loaded', {
        type: route.type,
        total: nextTotal,
        from: offset,
        size: limit,
      })
    } catch (cause) {
      if (disposed || sequence !== requestSequence) return
      status.value = 'error'
      message.value = errorText(cause, 'search.loadFailed')
      logError('search.load_failed', cause)
    }
  }

  async function retry(): Promise<void> {
    const query = lastQuery.value
    if (query !== null)
      await load({ type: query.type, keyword: query.keyword }, query.from, query.size)
  }
  function changePage(page: number): void {
    const query = lastQuery.value
    if (query === null) return
    const offset = (page - 1) * query.size
    if (offset === query.from) return
    void load({ type: query.type, keyword: query.keyword }, offset, query.size)
  }
  function changeSize(limit: number): void {
    const query = lastQuery.value
    if (query !== null && limit !== query.size)
      void load({ type: query.type, keyword: query.keyword }, 0, limit)
  }

  function canOpen(entry: SearchEntry): boolean {
    const type = SEARCH_TYPES.find((type) => type.value === entry.reference.type)
    return type !== undefined && can(type.permission) && can(type.detailPermission)
  }
  async function openEntry(entry: SearchEntry): Promise<void> {
    if (opening.value) return
    actionError.value = ''
    if (!canOpen(entry)) {
      actionError.value = t('search.forbidden')
      logger.warn('search.detail_forbidden', { type: entry.reference.type })
      return
    }
    const sequence = requestSequence
    opening.value = true
    try {
      const reference = entry.reference
      if (reference.type === 'sales-orders') {
        const id = await searchService.salesOrderId(reference.order_no)
        if (disposed || sequence !== requestSequence || !canOpen(entry)) return
        navigate(`/features/orders/pages/detail/index?id=${id}`)
      } else if (reference.type === 'products') {
        navigate(`/features/catalog/pages/products/detail?id=${reference.id}`)
      } else {
        navigate(`/features/customers/pages/detail/index?id=${reference.id}`)
      }
    } catch (cause) {
      if (disposed || sequence !== requestSequence) return
      actionError.value = errorText(cause, 'search.detailFailed')
      logError('search.detail_failed', cause)
    } finally {
      if (!disposed) opening.value = false
    }
  }

  /**
   * 搜索记录页与图片搜索页都是显式不可用说明页（后端没有记录查询/图片识别端点），
   * 入口本身仍要可达，否则用户无从得知"能力缺失"与"页面损坏"的区别。
   * 目标页不渲染任何可操作控件，跳转失败照常留痕并提示。
   */
  function openImageInfo(): void {
    navigate('/features/search/pages/image/index')
  }

  function openRecordsInfo(): void {
    navigate('/features/search/pages/records/index')
  }

  async function loadDocTypes(): Promise<void> {
    if (!can('doc-types:read')) return
    const sequence = ++docSequence
    docStatus.value = 'loading'
    docMessage.value = ''
    try {
      const types = await searchService.docTypes()
      if (disposed || sequence !== docSequence) return
      const labels = {
        Product: 'search.products',
        Customer: 'search.customers',
        SalesOrder: 'search.salesOrders',
      } as const
      docRows.value = types.map((type) => ({
        label: t(labels[type.type]),
        value: String(type.doc_count),
      }))
      docStatus.value = 'success'
    } catch (cause) {
      if (disposed || sequence !== docSequence) return
      docStatus.value = 'error'
      docMessage.value = errorText(cause, 'search.docTypesFailed')
      logError('search.doc_types_failed', cause)
    }
  }

  return {
    allowedTypes,
    entries,
    total,
    from,
    size,
    status,
    message,
    inputErrorKey,
    actionError,
    opening,
    docStatus,
    docMessage,
    docRows,
    loadDocTypes,
    page: computed(() => Math.floor(from.value / size.value) + 1),
    canRetry: computed(() => lastQuery.value !== null),
    load,
    retry,
    changePage,
    changeSize,
    openResults,
    openImageInfo,
    openRecordsInfo,
    canOpen,
    openEntry,
  }
}
