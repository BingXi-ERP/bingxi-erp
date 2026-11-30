/**
 * app 内路由的统一校验口径：详情页 action_url 与公告富文本 a[href] 共用同一实现，
 * 避免两处各写一套导致一处收紧、另一处仍可绕过。
 *
 * - path 必须精确命中调用方白名单，不接受前缀命中，也不接受独立的 . / .. 路径段；
 * - 查询串逐项 decodeURIComponent 后检查：redirect 类键、非标识符键、
 *   协议/协议相对/反斜杠外链值与 . / .. 段一律拒绝；
 * - 合法时返回原文供导航使用，任何不合法输入返回 null 由调用方显式记录并降级。
 */

/** 查询串中不得出现的跳转键（解码后转小写比对）。 */
const REDIRECT_KEYS = new Set([
  'redirect',
  'redirect_uri',
  'redirect_url',
  'redirect_to',
  'url',
  'uri',
  'to',
  'target',
  'path',
  'return',
  'return_url',
  'return_to',
  'back',
  'next',
  'goto',
  'callback',
  'forward',
])

/** 值一旦形如协议、协议相对地址、反斜杠路径即视为外链。 */
const FORBIDDEN_VALUE = /^(?:[a-z][a-z\d+.-]*:|\/\/|\/\\|\\\\)/i

/** 独立的 . / .. 路径段；不误伤 v1.2 这类普通取值。 */
const TRAVERSAL_SEGMENT = /(?:^|\/)\.\.?(?:\/|$)/

export function resolveInternalRoute(raw: string, allowedRoutes: readonly string[]): string | null {
  if (!raw.startsWith('/') || raw.startsWith('//') || raw.includes('\\') || raw.includes('#'))
    return null
  if ([...raw].some((char) => char.charCodeAt(0) <= 0x1f || char.charCodeAt(0) === 0x7f))
    return null
  const queryIndex = raw.indexOf('?')
  const path = queryIndex === -1 ? raw : raw.slice(0, queryIndex)
  if (TRAVERSAL_SEGMENT.test(path) || !allowedRoutes.includes(path)) return null
  if (queryIndex === -1) return raw

  const query = raw.slice(queryIndex + 1)
  for (const pair of query.split('&')) {
    if (pair.length === 0) return null
    const separator = pair.indexOf('=')
    const rawKey = separator === -1 ? pair : pair.slice(0, separator)
    const rawValue = separator === -1 ? '' : pair.slice(separator + 1)
    let key: string
    let value: string
    try {
      key = decodeURIComponent(rawKey)
      value = decodeURIComponent(rawValue)
    } catch {
      return null
    }
    if (REDIRECT_KEYS.has(key.toLowerCase())) return null
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) return null
    if (
      FORBIDDEN_VALUE.test(value) ||
      value.includes('\\') ||
      value.includes('?') ||
      value.includes('#') ||
      TRAVERSAL_SEGMENT.test(value)
    )
      return null
  }
  return raw
}
