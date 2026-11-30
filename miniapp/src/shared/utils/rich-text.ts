import { DomUtils, parseDocument } from 'htmlparser2'

/**
 * 富文本净化器：把后端公告正文解析为只含安全节点的树。
 *
 * 输出节点形状（name/attrs/children/text）与微信 rich-text 组件的 nodes 约定一致，
 * SafeRichText 直接消费；任何未在白名单内的标签、属性与链接一律在此层剥离：
 * 可执行/非散文容器（script、style、注释、指令等）连同子树整棵丢弃，
 * 未知普通标签拆开只保留其中的安全子节点，
 * a 标签仅当 href 命中内部路由白名单时保留链接，否则降级为无链接文本容器。
 */
export interface RichTextNode {
  name: string
  attrs?: Record<string, string>
  children?: RichTextNode[]
  text?: string
}

type DomNode = ReturnType<typeof DomUtils.getChildren>[number]

const ALLOWED_TAGS = new Set([
  'p',
  'br',
  'strong',
  'b',
  'em',
  'i',
  'u',
  'ul',
  'ol',
  'li',
  'blockquote',
  'h1',
  'h2',
  'h3',
  'a',
])

/** 内容不是散文而是载荷的普通标签：即使类型仍是 tag 也整棵丢弃，不做拆开保留。 */
const DROP_TAGS = new Set([
  'iframe',
  'frame',
  'object',
  'embed',
  'form',
  'input',
  'button',
  'textarea',
  'select',
  'link',
  'meta',
  'base',
  'noscript',
  'template',
  'svg',
  'math',
])

/** 公告正文允许跳转的 app 内页面；比对时对 path 做整段前缀隔离，防 orders-x 之类蹭前缀。 */
const ALLOWED_ROUTES = [
  '/features/orders/pages/detail/index',
  '/features/customers/pages/detail/index',
  '/features/products/pages/products/detail',
  '/features/payments/pages/detail/index',
  '/features/sales-returns/pages/detail/index',
]

function safeHref(value: string): string | undefined {
  if (!value.startsWith('/') || value.startsWith('//')) return undefined
  const path = value.split('?')[0] ?? ''
  return ALLOWED_ROUTES.some((route) => path === route || path.startsWith(`${route}/`))
    ? value
    : undefined
}

function walk(node: DomNode): RichTextNode[] {
  if (node.type === 'text') {
    return node.data ? [{ name: '#text', text: node.data }] : []
  }
  if (node.type === 'tag') {
    if (DROP_TAGS.has(node.name)) return []
    if (!ALLOWED_TAGS.has(node.name)) return DomUtils.getChildren(node).flatMap(walk)
    const result: RichTextNode = { name: node.name }
    if (node.name === 'a') {
      const href = node.attribs.href ? safeHref(node.attribs.href) : undefined
      if (href) result.attrs = { href }
    }
    const children = DomUtils.getChildren(node).flatMap(walk)
    if (children.length > 0) result.children = children
    return [result]
  }
  // script/style 元素、注释、指令（含 CDATA）等非普通标签节点：整棵丢弃。
  return []
}

export function sanitizeRichText(source: string): RichTextNode[] {
  return DomUtils.getChildren(parseDocument(source)).flatMap(walk)
}
