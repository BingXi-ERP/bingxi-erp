import automator from 'miniprogram-automator'
import { spawnSync } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { beforeAll, describe, expect, it } from 'vitest'
import { requiredEnv, withMiniProgram } from './automator'

type MiniProgram = Awaited<ReturnType<typeof automator.connect>>
type Page = NonNullable<Awaited<ReturnType<MiniProgram['currentPage']>>>
type Element = NonNullable<Awaited<ReturnType<Page['$']>>>
type RecordValue = Record<string, unknown>
type Scope = 'ALL' | 'DEPT' | 'ROLE' | 'CUSTOM'
const API = '/api/v1/erp'
const CENTER = '/features/notifications/pages/center/index'
const LIST = '/features/notifications/pages/list/index'
const DETAIL = '/features/notifications/pages/detail/index'

function record(value: unknown): RecordValue {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error('Expected a JSON object')
  }
  return value as RecordValue
}

function integer(value: unknown, minimum = 0): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < minimum) {
    throw new Error('Expected a safe integer within range')
  }
  return value
}

function rows(value: unknown): RecordValue[] {
  if (!Array.isArray(value)) throw new Error('Expected an array')
  return value.map(record)
}

async function step<T>(name: string, run: () => Promise<T>): Promise<T> {
  console.info('NOTIFICATIONS_E2E_STEP_START', { name })
  try {
    const result = await run()
    console.info('NOTIFICATIONS_E2E_STEP_OK', { name })
    return result
  } catch (error) {
    console.error('NOTIFICATIONS_E2E_STEP_FAILED', { name })
    throw error
  }
}

// 只读 psql 核对与 HTTP 相同的数据库，连接凭据仅经子进程环境传递，不进入日志或参数。
function databaseQuery(sql: string): unknown {
  const url = new URL(requiredEnv('E2E_NOTIFICATION_DATABASE_URL'))
  const database = decodeURIComponent(url.pathname.slice(1))
  if (!['postgres:', 'postgresql:'].includes(url.protocol) || !database.endsWith('_test')) {
    throw new Error('Notification E2E requires a dedicated PostgreSQL database ending in _test')
  }
  const result = spawnSync('psql', ['-X', '-A', '-t', '-v', 'ON_ERROR_STOP=1', '-c', sql], {
    encoding: 'utf8',
    timeout: 30_000,
    env: {
      ...process.env,
      PGHOST: url.hostname,
      PGPORT: url.port || '5432',
      PGDATABASE: database,
      PGUSER: decodeURIComponent(url.username),
      PGPASSWORD: decodeURIComponent(url.password),
      PGSSLMODE: url.searchParams.get('sslmode') ?? 'prefer',
      PGCONNECT_TIMEOUT: '10',
      PGOPTIONS: '-c default_transaction_read_only=on',
    },
  })
  if (result.error || result.status !== 0) {
    console.error('NOTIFICATIONS_E2E_DATABASE_FAILED', { status: result.status })
    throw new Error(
      'Read-only PostgreSQL verification failed; check psql and test DB configuration',
    )
  }
  return JSON.parse(result.stdout.trim()) as unknown
}

class RealApi {
  private readonly cookies = new Map<string, string>()
  private readonly origin: string

  constructor() {
    const url = new URL(requiredEnv('E2E_BASE_URL'))
    if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password) {
      throw new Error('E2E_BASE_URL must be an HTTP(S) origin without credentials')
    }
    this.origin = url.origin
  }

  async request(
    method: 'GET' | 'POST' | 'DELETE',
    path: string,
    body?: unknown,
    expectedStatus = 200,
  ): Promise<unknown> {
    return step(`${method} ${path} -> ${expectedStatus}`, async () => {
      const headers: Record<string, string> = { 'X-Requested-With': 'XMLHttpRequest' }
      if (body !== undefined) headers['Content-Type'] = 'application/json'
      if (this.cookies.size > 0) {
        headers.Cookie = [...this.cookies].map(([key, value]) => `${key}=${value}`).join('; ')
        if (method !== 'GET') {
          const csrf = this.cookies.get('csrf_token')
          if (!csrf) throw new Error('Authenticated mutation requires a real CSRF cookie')
          headers['x-csrf-token'] = csrf
        }
      }
      const response = await fetch(new URL(`${API}${path}`, this.origin), {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
        signal: AbortSignal.timeout(30_000),
        redirect: 'error',
      })
      for (const cookie of response.headers.getSetCookie()) {
        const separator = cookie.indexOf('=')
        if (separator <= 0) throw new Error('Malformed Set-Cookie header')
        this.cookies.set(cookie.slice(0, separator), cookie.slice(separator + 1).split(';')[0]!)
      }
      const envelope = record(await response.json())
      // 不记录登录载荷、Cookie、token、通知正文或用户个人信息。
      console.info('NOTIFICATIONS_E2E_HTTP_RESULT', {
        method,
        path,
        status: response.status,
        code: envelope.code,
        traceId: envelope.trace_id,
      })
      expect(response.status).toBe(expectedStatus)
      if (expectedStatus !== 200) {
        expect(typeof envelope.code).toBe('string')
        expect(typeof envelope.trace_id).toBe('string')
        return envelope
      }
      expect(envelope.code).toBe(200)
      expect(envelope).toHaveProperty('data')
      return envelope.data
    })
  }

  async login(username: string, password: string): Promise<RecordValue> {
    const data = record(await this.request('POST', '/auth/login', { username, password }))
    expect(data.password_expired).toBe(false)
    const user = record(data.user)
    expect(user.username).toBe(username)
    const current = record(await this.request('GET', '/auth/me'))
    expect(current.id).toBe(user.id)
    expect(current.username).toBe(username)
    return current
  }
}

interface Actor {
  id: number
  roleId: number
  departmentId: number
  username: string
  password: string
  api: RealApi
}

let admin: RealApi
let reader: Actor
let outsider: Actor
let noOa: Actor
let draftId: number
const announcements = new Map<Scope, number>()
const runId = randomUUID().replaceAll('-', '')

async function createActor(label: string, oaRead: boolean): Promise<Actor> {
  const role = record(
    await admin.request('POST', '/roles', {
      name: `notification-e2e-${label}-${runId}`,
      code: `ne_${label}_${runId}`,
      is_system: false,
    }),
  )
  const roleId = integer(role.id, 1)
  const permissions = [
    ['notifications', 'read'],
    ['notifications', 'delete'],
    ['dashboard', 'read'],
  ]
  if (oaRead) permissions.push(['oa-announcements', 'read'])
  for (const [resource_type, action] of permissions) {
    await admin.request('POST', `/roles/${roleId}/permissions`, {
      resource_type,
      action,
      allowed: true,
      resource_id: null,
    })
  }
  const department = record(
    await admin.request('POST', '/departments', { name: `notification-e2e-${label}-${runId}` }),
  )
  const departmentId = integer(department.id, 1)
  const username = `ne_${label}_${runId}`
  const password = `Q7!${randomUUID()}aZ`
  const user = record(
    await admin.request('POST', '/users', {
      username,
      password,
      role_id: roleId,
      department_id: departmentId,
    }),
  )
  const id = integer(user.id, 1)
  const api = new RealApi()
  const profile = await api.login(username, password)
  expect(profile.role_id).toBe(roleId)
  expect(profile.department_id).toBe(departmentId)
  expect(profile.permissions).toEqual(expect.arrayContaining(['notifications:read']))
  expect(profile.permissions).not.toContain('oa-announcements:create')
  expect(profile.permissions).not.toContain('notifications:create')
  if (oaRead) expect(profile.permissions).toContain('oa-announcements:read')
  else expect(profile.permissions).not.toContain('oa-announcements:read')
  const stored = record(
    databaseQuery(
      `SELECT json_build_object('id',id,'username',username) FROM users WHERE id=${id}`,
    ),
  )
  expect(stored).toEqual({ id, username })
  console.info('NOTIFICATIONS_E2E_ACTOR_PERSISTED', { label, id, roleId, departmentId })
  return { id, roleId, departmentId, username, password, api }
}

async function allRows(api: RealApi, path: string, key: 'list' | 'items'): Promise<RecordValue[]> {
  const collected: RecordValue[] = []
  for (let page = 1; page <= 1000; page += 1) {
    const separator = path.includes('?') ? '&' : '?'
    const data = record(await api.request('GET', `${path}${separator}page=${page}&page_size=100`))
    expect(data.page).toBe(page)
    expect(data.page_size).toBe(100)
    const total = integer(data.total)
    const items = rows(data[key])
    collected.push(...items)
    expect(new Set(collected.map((item) => integer(item.id, 1))).size).toBe(collected.length)
    if (collected.length === total) return collected
    expect(items.length).toBeGreaterThan(0)
    expect(collected.length).toBeLessThan(total)
  }
  throw new Error('Pagination exceeded the server page limit')
}

async function unreadSnapshot(actor: Actor): Promise<number> {
  const unread = await allRows(actor.api, '/notifications?status=UNREAD', 'list')
  expect(unread.every((item) => item.user_id === actor.id && item.status === 'UNREAD')).toBe(true)
  const count = integer(await actor.api.request('GET', '/notifications/unread-count'))
  expect(count).toBe(unread.length)
  return count
}

async function deliver(label: string): Promise<RecordValue> {
  const title = `notification-e2e-${label}-${runId}`
  const delivery = record(
    await admin.request('POST', '/notifications/announcement', {
      user_ids: [reader.id],
      title,
      content: `Notification acceptance ${runId}`,
    }),
  )
  expect(delivery.delivered_count).toBe(1)
  const matched = (await allRows(reader.api, '/notifications', 'list')).filter(
    (item) => item.title === title,
  )
  // 唯一标题只约束本次投递，不假定共享列表总共恰好一条。
  expect(matched).toHaveLength(1)
  const item = record(matched[0])
  expect(item.status).toBe('UNREAD')
  return item
}

async function element(page: Page, selector: string): Promise<Element> {
  const result = await page.$(selector)
  if (!result) throw new Error(`Missing runtime element: ${selector}`)
  return result
}

async function route(miniProgram: MiniProgram, path: string): Promise<Page> {
  // automator Page.path 是不带前导斜杠的页面路径；导航 URL 则以斜杠开头。
  const expectedPath = path.slice(1)
  await expect
    .poll(async () => (await miniProgram.currentPage())?.path, { timeout: 30_000 })
    .toBe(expectedPath)
  const page = await miniProgram.currentPage()
  if (!page) throw new Error('Current page missing after navigation')
  expect((await miniProgram.pageStack()).at(-1)?.path).toBe(expectedPath)
  console.info('NOTIFICATIONS_E2E_ROUTE_OK', { path: expectedPath })
  return page
}

async function loginUi(miniProgram: MiniProgram, actor: Actor): Promise<Page> {
  await step('real password login and workspace', async () => {
    const opened = await miniProgram.reLaunch('/pages/login/index')
    if (!opened) throw new Error('Login page missing')
    const page = await route(miniProgram, '/pages/login/index')
    // Page.waitFor(string) 只接受元素选择器，不能拿路由字符串等待导航。
    await page.waitFor('input[name="username"]')
    await page.waitFor('input[name="password"]')
    const username = await page.$('input[name="username"]')
    const password = await page.$('input[name="password"]')
    if (
      !(username instanceof automator.InputElement) ||
      !(password instanceof automator.InputElement)
    ) {
      throw new Error('Password login inputs missing')
    }
    await username.input(actor.username)
    await password.input(actor.password)
    await page.callMethod('onSubmit')
    const workspace = await route(miniProgram, '/features/workspace/pages/index/index')
    await workspace.waitFor('[data-test="workspace-user"]')
    expect(await (await element(workspace, '.workspace__user-name')).text()).toBe(actor.username)
  })
  const workspace = await miniProgram.currentPage()
  if (!workspace) throw new Error('Workspace missing')
  await (await element(workspace, '[data-test="workspace-notifications"]')).tap()
  return route(miniProgram, CENTER)
}

async function ready(page: Page): Promise<void> {
  await expect
    .poll(
      async () => {
        if (await page.$('.state-view__error')) throw new Error('Runtime page entered error state')
        return (await page.$('.state-view__hint')) === null
      },
      { timeout: 30_000 },
    )
    .toBe(true)
}

async function badge(page: Page, count: number): Promise<void> {
  await expect
    .poll(
      async () => {
        const node = await page.$('[data-test="unread-badge"]')
        return node ? (await node.text()).trim() : null
      },
      { timeout: 30_000 },
    )
    .toBe(count === 0 ? null : String(count))
}

async function findCard(page: Page, title: string): Promise<Element> {
  await expect
    .poll(
      async () => {
        const titles = (await page.$$('[data-test="notification-title"]')) as Element[]
        return Promise.all(titles.map(async (node) => (await node.text()).trim()))
      },
      { timeout: 30_000 },
    )
    .toContain(title)
  for (const card of (await page.$$('[data-test="notification-card"]')) as Element[]) {
    const titleNode = await card.$('[data-test="notification-title"]')
    if (titleNode && (await titleNode.text()).trim() === title) return card
  }
  throw new Error('Unique notification card missing')
}

function persistedNotification(id: number): RecordValue {
  return record(
    databaseQuery(
      `SELECT json_build_object('id',id,'status',status,'has_read_at',read_at IS NOT NULL) FROM notifications WHERE id=${integer(id, 1)}`,
    ),
  )
}

describe('miniapp notifications: real backend and PostgreSQL', () => {
  beforeAll(async () => {
    await step('prepare isolated real fixtures', async () => {
      const postgres = record(
        databaseQuery(
          "SELECT json_build_object('version',version(),'database',current_database())",
        ),
      )
      expect(postgres.version).toEqual(expect.stringContaining('PostgreSQL'))
      admin = new RealApi()
      const adminUser = await admin.login(requiredEnv('E2E_USERNAME'), requiredEnv('E2E_PASSWORD'))
      const storedAdmin = record(
        databaseQuery(
          `SELECT json_build_object('id',id,'username',username) FROM users WHERE id=${integer(adminUser.id, 1)}`,
        ),
      )
      expect(storedAdmin).toEqual({ id: adminUser.id, username: adminUser.username })
      reader = await createActor('reader', true)
      outsider = await createActor('outside', true)
      noOa = await createActor('nooa', false)
      for (const scope of ['ALL', 'DEPT', 'ROLE', 'CUSTOM'] as const) {
        const config = {
          ALL: null,
          DEPT: { department_ids: [reader.departmentId] },
          ROLE: { role_ids: [reader.roleId] },
          CUSTOM: { user_ids: [reader.id] },
        }[scope]
        const date = new Date().toISOString().slice(0, 10)
        const announcement = record(
          await admin.request('POST', '/oa-announcements', {
            title: `notification-e2e-${scope}-${runId}`,
            content: `<p>Announcement acceptance ${runId}</p>`,
            announcement_type: 'NOTICE',
            publish_date: date,
            effective_date: date,
            visibility_scope: scope,
            visible_scope_config: config,
          }),
        )
        const id = integer(announcement.id, 1)
        expect(announcement.status).toBe('DRAFT')
        announcements.set(scope, id)
        const published = record(await admin.request('POST', `/oa-announcements/${id}/publish`))
        expect(published.status).toBe('PUBLISHED')
        expect(published.visibility_scope).toBe(scope)
      }
      const date = new Date().toISOString().slice(0, 10)
      const draft = record(
        await admin.request('POST', '/oa-announcements', {
          title: `notification-e2e-draft-${runId}`,
          content: '<p>Unpublished acceptance announcement</p>',
          announcement_type: 'NOTICE',
          publish_date: date,
          effective_date: date,
          visibility_scope: 'ALL',
        }),
      )
      draftId = integer(draft.id, 1)
      expect(draft.status).toBe('DRAFT')
      await deliver('baseline')
      console.info('NOTIFICATIONS_E2E_FIXTURES_RETAINED', {
        runId,
        reason: 'Dedicated test DB fixtures retained for diagnostics; never run against production',
        readerId: reader.id,
        outsiderId: outsider.id,
        noOaId: noOa.id,
        draftId,
        announcementIds: [...announcements.values()],
      })
    })
  }, 180_000)

  it('password login opens center with unread count matching the complete real list', async () => {
    await step('center count and first page', async () => {
      const count = await unreadSnapshot(reader)
      expect(count).toBeGreaterThan(0)
      const first = record(await reader.api.request('GET', '/notifications?page=1&page_size=10'))
      await withMiniProgram(async (miniProgram) => {
        const center = await loginUi(miniProgram, reader)
        await ready(center)
        await badge(center, count)
        const titles = (await center.$$('[data-test="notification-title"]')) as Element[]
        expect(await Promise.all(titles.map(async (node) => (await node.text()).trim()))).toEqual(
          rows(first.list).map((item) => item.title),
        )
      })
    })
  })

  it('opening an unread detail persists READ and decrements the center badge on return', async () => {
    await step('detail automatic read', async () => {
      const item = await deliver('detail')
      const id = integer(item.id, 1)
      const before = await unreadSnapshot(reader)
      await withMiniProgram(async (miniProgram) => {
        const center = await loginUi(miniProgram, reader)
        await ready(center)
        await badge(center, before)
        await (await findCard(center, String(item.title))).tap()
        const detail = await route(miniProgram, DETAIL)
        await detail.waitFor('[data-test="notification-detail"]')
        expect(await (await element(detail, '.notifications__detail-title')).text()).toBe(
          item.title,
        )
        await expect
          .poll(async () => persistedNotification(id), { timeout: 30_000 })
          .toEqual({ id, status: 'READ', has_read_at: true })
        const storedList = await allRows(reader.api, '/notifications?status=READ', 'list')
        expect(storedList.map((row) => row.id)).toContain(id)
        expect(await unreadSnapshot(reader)).toBe(before - 1)
        await miniProgram.navigateBack()
        const returned = await route(miniProgram, CENTER)
        await ready(returned)
        await badge(returned, before - 1)
      })
    })
  })

  it('native delete confirmation removes the notification from UI and persisted lists', async () => {
    await step('delete unread notification', async () => {
      const item = await deliver('delete')
      const id = integer(item.id, 1)
      const before = await unreadSnapshot(reader)
      await withMiniProgram(async (miniProgram) => {
        await loginUi(miniProgram, reader)
        const list = await miniProgram.navigateTo(`${LIST}?kind=notification`)
        if (!list) throw new Error('Notification list missing')
        await route(miniProgram, LIST)
        const card = await findCard(list, String(item.title))
        const button = await card.$('[data-test="notification-delete"]')
        if (!button) throw new Error('Delete permission button missing')
        await button.tap()
        await miniProgram.native().confirmModal()
        await expect
          .poll(async () => persistedNotification(id).status, { timeout: 30_000 })
          .toBe('DELETED')
        await expect
          .poll(
            async () => {
              const cards = (await list.$$('[data-test="notification-title"]')) as Element[]
              return Promise.all(cards.map(async (node) => (await node.text()).trim()))
            },
            { timeout: 30_000 },
          )
          .not.toContain(item.title)
        await ready(list)
        expect(
          (await allRows(reader.api, '/notifications', 'list')).map((row) => row.id),
        ).not.toContain(id)
        const after = await unreadSnapshot(reader)
        expect(after).toBe(before - 1)
        expect(after).toBeLessThanOrEqual(before)
        await miniProgram.navigateBack()
        const center = await route(miniProgram, CENTER)
        await ready(center)
        await badge(center, after)
      })
    })
  })

  it('a role without oa-announcements:read cannot see the announcement tab', async () => {
    await step('no OA permission', async () => {
      await admin.request('POST', '/notifications/announcement', {
        user_ids: [noOa.id],
        title: `notification-e2e-nooa-${runId}`,
        content: 'No OA permission acceptance',
      })
      await noOa.api.request('GET', '/oa-announcements', undefined, 403)
      await withMiniProgram(async (miniProgram) => {
        const center = await loginUi(miniProgram, noOa)
        await ready(center)
        expect(await center.$('[data-test="notification-tab"]')).not.toBeNull()
        expect(await center.$('[data-test="announcement-tab"]')).toBeNull()
        await badge(center, await unreadSnapshot(noOa))
      })
    })
  })

  it('an ordinary reader receives 404 for a real draft announcement', async () => {
    await step('draft is not readable', async () => {
      const draft = record(await admin.request('GET', `/oa-announcements/${draftId}`))
      expect(draft.status).toBe('DRAFT')
      await reader.api.request('GET', `/oa-announcements/${draftId}`, undefined, 404)
      expect(
        (await allRows(reader.api, '/oa-announcements', 'items')).map((row) => row.id),
      ).not.toContain(draftId)
    })
  })

  for (const scope of ['ALL', 'DEPT', 'ROLE', 'CUSTOM'] as const) {
    it(`${scope} visibility agrees between real list, detail and miniapp announcement page`, async () => {
      await step(`scope ${scope}`, async () => {
        const id = integer(announcements.get(scope), 1)
        const detail = record(await reader.api.request('GET', `/oa-announcements/${id}`))
        expect(detail.id).toBe(id)
        expect(detail.status).toBe('PUBLISHED')
        expect(detail.visibility_scope).toBe(scope)
        expect(
          (await allRows(reader.api, '/oa-announcements', 'items')).map((row) => row.id),
        ).toContain(id)
        const outsideIds = (await allRows(outsider.api, '/oa-announcements', 'items')).map(
          (row) => row.id,
        )
        if (scope === 'ALL') {
          expect(outsideIds).toContain(id)
          expect(record(await outsider.api.request('GET', `/oa-announcements/${id}`)).id).toBe(id)
        } else {
          expect(outsideIds).not.toContain(id)
          await outsider.api.request('GET', `/oa-announcements/${id}`, undefined, 404)
        }
        await withMiniProgram(async (miniProgram) => {
          const center = await loginUi(miniProgram, reader)
          await ready(center)
          expect(await center.$('[data-test="announcement-tab"]')).not.toBeNull()
          await (await element(center, '[data-test="announcement-tab"]')).tap()
          await ready(center)
          const announcementList = await miniProgram.navigateTo(`${LIST}?kind=announcement`)
          if (!announcementList) throw new Error('Announcement list missing')
          await route(miniProgram, LIST)
          await ready(announcementList)
          const opened = await miniProgram.navigateTo(`${DETAIL}?kind=announcement&id=${id}`)
          if (!opened) throw new Error('Announcement detail missing')
          const page = await route(miniProgram, DETAIL)
          await page.waitFor('[data-test="announcement-detail"]')
          expect(await (await element(page, '.notifications__detail-title')).text()).toBe(
            detail.title,
          )
          expect(await page.$('rich-text')).not.toBeNull()
        })
      })
    })
  }
})
