import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent } from 'vue'
import SafeRichText from '../../src/shared/ui/SafeRichText.vue'
import { sanitizeRichText } from '../../src/shared/utils/rich-text'

describe('sanitizeRichText', () => {
  it('keeps allowed formatting and removes executable content', () => {
    const nodes = sanitizeRichText(
      '<p>hello <strong>world</strong><script>alert(1)</script><img src="https://evil.test/x" onerror="x"></p>',
    )
    const text = JSON.stringify(nodes)
    expect(text).toContain('hello')
    expect(text).toContain('strong')
    expect(text).not.toContain('script')
    expect(text).not.toContain('onerror')
    expect(text).not.toContain('evil.test')
  })

  it('allows only internal whitelisted links', () => {
    const nodes = sanitizeRichText(
      '<a href="/features/orders/pages/detail/index?id=1">order</a><a href="https://evil.test">bad</a>',
    )
    const text = JSON.stringify(nodes)
    expect(text).toContain('/features/orders/pages/detail/index?id=1')
    expect(text).not.toContain('https://evil.test')
  })

  it.each([
    ['absolute external link', '<a href="https://evil.test/x">x</a>'],
    ['protocol-relative link', '<a href="//evil.test/x">x</a>'],
    ['javascript pseudo protocol', '<a href="javascript:alert(1)">x</a>'],
    ['data URI', '<a href="data:text/html,base64">x</a>'],
    ['non-whitelisted internal route', '<a href="/features/auth/pages/login/index">x</a>'],
    ['route prefix collision', '<a href="/features/orders-x/pages/detail/index">x</a>'],
    [
      'whitelisted route plus foreign path segment',
      '<a href="/features/orders/pages/detail/index/../../admin/pages/index">x</a>',
    ],
    [
      'traversal segment in query value',
      '<a href="/features/orders/pages/detail/index?id=1&page=../admin">x</a>',
    ],
    [
      'redirect query key',
      '<a href="/features/orders/pages/detail/index?id=1&redirect=https://evil.test">x</a>',
    ],
    [
      'encoded redirect query key',
      '<a href="/features/orders/pages/detail/index?id=1&red%69rect=https://evil.test">x</a>',
    ],
    [
      'external link in query value',
      '<a href="/features/orders/pages/detail/index?id=1&url=https://evil.test">x</a>',
    ],
    [
      'protocol relative link in query value',
      '<a href="/features/orders/pages/detail/index?id=1&next=//evil.test">x</a>',
    ],
    ['fragment suffix', '<a href="/features/orders/pages/detail/index?id=1#evil.test">x</a>'],
  ])('drops href for %s', (_case, markup) => {
    const text = JSON.stringify(sanitizeRichText(markup))
    expect(text).not.toContain('href')
    expect(text).not.toContain('evil.test')
    expect(text).not.toContain('javascript:')
    expect(text).not.toContain('data:')
    expect(text).not.toContain('login')
  })

  it('keeps an exact whitelisted route with safe query keys', () => {
    const href = '/features/customers/pages/detail/index?id=2&tab=orders'
    const nodes = sanitizeRichText(`<a href="${href}">customer</a>`)
    expect(nodes[0]?.attrs?.href).toBe(href)
  })

  it('keeps the anchor element but strips a rejected href', () => {
    const nodes = sanitizeRichText('<a href="https://evil.test">keep me</a>')
    expect(nodes).toHaveLength(1)
    expect(nodes[0]?.name).toBe('a')
    expect(nodes[0]?.attrs).toBeUndefined()
    expect(JSON.stringify(nodes)).toContain('keep me')
  })

  it('strips href from non-anchor allowed tags even when the route is whitelisted', () => {
    const nodes = sanitizeRichText(
      '<p href="/features/orders/pages/detail/index?id=1">para</p><strong href="/features/customers/pages/detail/index">bold</strong>',
    )
    expect(nodes).toHaveLength(2)
    expect(nodes[0]?.name).toBe('p')
    expect(nodes[0]?.attrs).toBeUndefined()
    expect(nodes[1]?.name).toBe('strong')
    expect(nodes[1]?.attrs).toBeUndefined()
    expect(JSON.stringify(nodes)).not.toContain('href')
  })

  it.each(['onclick', 'onerror', 'onload', 'style'] as const)(
    'drops the %s attribute from allowed tags',
    (attr) => {
      const text = JSON.stringify(
        sanitizeRichText(
          `<p ${attr}="alert(1)">body</p><a href="/features/orders/pages/detail/index" ${attr}="x">l</a>`,
        ),
      )
      expect(text).not.toContain(attr)
      expect(text).not.toContain('alert(1)')
    },
  )

  it('unwraps disallowed containers but keeps their allowed children', () => {
    const nodes = sanitizeRichText(
      '<div><p>inside</p></div><iframe src="https://evil.test"></iframe>',
    )
    const text = JSON.stringify(nodes)
    expect(text).toContain('inside')
    expect(text).not.toContain('div')
    expect(text).not.toContain('iframe')
    expect(text).not.toContain('evil.test')
  })

  it('drops dangerous elements entirely including their payload text', () => {
    const text = JSON.stringify(
      sanitizeRichText('<script>var secret = 1</script><style>p{}</style>'),
    )
    expect(text).not.toContain('secret')
    expect(text).not.toContain('var secret')
  })

  it('keeps the declared safe whitelist tags and their nesting', () => {
    const nodes = sanitizeRichText(
      '<h2>title</h2><p>a</p><br><ul><li><blockquote><em><strong><b><i><u>x</u></i></b></strong></em></blockquote></li></ol>',
    )
    const names: string[] = []
    const collect = (list: { name: string; children?: unknown }[]) => {
      for (const node of list) {
        names.push(node.name)
        if (Array.isArray(node.children)) collect(node.children as typeof list)
      }
    }
    collect(nodes)
    expect(names).toEqual([
      'h2',
      '#text',
      'p',
      '#text',
      'br',
      'ul',
      'li',
      'blockquote',
      'em',
      'strong',
      'b',
      'i',
      'u',
      '#text',
    ])
  })

  it('returns an empty node list for empty input', () => {
    expect(sanitizeRichText('')).toEqual([])
  })
})

describe('SafeRichText', () => {
  const RichTextStub = defineComponent({
    name: 'RichText',
    props: { nodes: Array },
    template: '<div class="rich-text-stub" />',
  })

  function mountSafe(content: string) {
    return mount(SafeRichText, {
      props: { content },
      global: { stubs: { 'rich-text': RichTextStub } },
    })
  }

  it('passes sanitized nodes to the rich-text component', () => {
    const wrapper = mountSafe('<p>hi <script>alert(1)</script></p>')
    const nodes = wrapper.findComponent(RichTextStub).props('nodes') as unknown[]
    expect(JSON.stringify(nodes)).toContain('hi')
    expect(JSON.stringify(nodes)).not.toContain('script')
    expect(JSON.stringify(nodes)).not.toContain('alert')
  })

  it('recomputes nodes when the content prop changes', async () => {
    const wrapper = mountSafe('<p>first</p>')
    await wrapper.setProps({ content: '<p>second</p>' })
    const nodes = wrapper.findComponent(RichTextStub).props('nodes') as unknown[]
    const text = JSON.stringify(nodes)
    expect(text).toContain('second')
    expect(text).not.toContain('first')
  })
})
