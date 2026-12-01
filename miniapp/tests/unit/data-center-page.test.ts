import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { createTranslator, dictionaries, type MessageKey } from '../../src/shared/i18n'
import { hasPermission } from '../../src/shared/stores/permissions'
import { normalizeDecimals } from '../../src/shared/trade'
import {
  DATA_CENTER_SECTIONS,
  canReadDataCenter,
  canReadSection,
  moneySchema,
  timeSeriesSchema,
  kpiSchema,
  customerRankSchema,
  productRankSchema,
} from '../../src/features/data-center/types'

// Pure permission/schema checks and source contracts only. These do not mount a page,
// replace authentication/HTTP, or claim to prove a live backend or rendered loading state.
const root = (file: string) => fileURLToPath(new URL(`../../../${file}`, import.meta.url))
const read = (file: string) => readFileSync(root(file), 'utf8').replace(/\r\n/g, '\n')
const can = (grants: string[]) => (required: string | string[]) => hasPermission(required, grants)

function roleBlock(source: string, role: string): string {
  const block = source.match(new RegExp(`"${role}",\\s*&\\[([\\s\\S]*?)\\]`))
  if (block === null) throw new Error(`Missing role ${role}`)
  return block[1]!
}

describe('data center production permission predicates (no session mocks)', () => {
  it.each([
    { grants: [], sections: [] },
    { grants: ['orders:read', 'data-center:read'], sections: [] },
    { grants: ['statistics:read'], sections: [] },
    { grants: ['color-cards:read'], sections: [] },
    { grants: ['dashboard:read'], sections: ['dashboard'] },
    { grants: ['bi-analysis:read'], sections: ['overview', 'sales'] },
    { grants: ['bi-analysis:*'], sections: ['overview', 'sales'] },
    { grants: ['page-view:read'], sections: ['pageViews'] },
    { grants: ['statistics:read', 'color-cards:read'], sections: ['colorCards'] },
    { grants: ['statistics:read', 'color-cards:*'], sections: ['colorCards'] },
    { grants: ['statistics:create', 'color-cards:read'], sections: [] },
    { grants: ['page-view:create'], sections: [] },
    { grants: ['*:read'], sections: DATA_CENTER_SECTIONS.map((section) => section.value) },
    { grants: ['*:*'], sections: DATA_CENTER_SECTIONS.map((section) => section.value) },
  ])('exposes exactly $sections for $grants', ({ grants, sections }) => {
    const allowed = DATA_CENTER_SECTIONS.filter((section) =>
      canReadSection(section.value, can(grants)),
    ).map((section) => section.value)
    expect(allowed).toEqual(sections)
    expect(canReadDataCenter(can(grants))).toBe(sections.length > 0)
  })

  it('re-evaluates revoked permissions rather than retaining a previous grant', () => {
    const grants = ['statistics:read', 'color-cards:read']
    const check = can(grants)
    expect(canReadSection('colorCards', check)).toBe(true)
    grants.pop()
    expect(canReadSection('colorCards', check)).toBe(false)
    expect(canReadDataCenter(check)).toBe(false)
  })
})

describe('data center source contracts (not HTTP/runtime acceptance)', () => {
  it('matches required monetary schema keys to the actual Rust String DTOs', () => {
    const source = read('backend/src/services/bi_analysis_ops/types.rs')
    for (const [name, schema, keys] of [
      ['TimeSeriesPoint', timeSeriesSchema, ['total_amount', 'profit_amount']],
      ['KpiSummary', kpiSchema, ['total_sales', 'avg_order_value']],
      ['CustomerRank', customerRankSchema, ['total_amount']],
      ['ProductRank', productRankSchema, ['total_amount']],
    ] as const) {
      const body = source.match(new RegExp(`pub struct ${name} \\{([\\s\\S]*?)\\n\\}`))
      expect(body, `Missing Rust DTO ${name}`).not.toBeNull()
      for (const key of keys) {
        expect(body![1]).toContain(`pub ${key}: String,`)
        expect(schema.shape[key]).toBe(moneySchema)
      }
    }
  })

  it('preserves exact decimal text through the actual display normalizer and rejects numeric money', () => {
    for (const [input, expected] of [
      ['9007199254740993.2500', '9007199254740993.25'],
      ['0.30', '0.3'],
      ['-0.0200', '-0.02'],
    ]) {
      expect(normalizeDecimals([moneySchema.parse(input)])).toEqual([expected])
    }
    for (const invalid of [1234.56, null, '1e3', 'NaN', 'Infinity', '', ' 12.3 '])
      expect(moneySchema.safeParse(invalid).success).toBe(false)
  })

  it('registers the two URL-derived resources once and clears their debt exemptions', () => {
    const registry = read('backend/src/services/init_service.rs')
      .split('pub const PERMISSION_RESOURCES:')[1]!
      .split('];')[0]!
    const baseline = read('backend/tests/resource_key_baseline.txt').split('\n')
    for (const resource of ['page-view', 'statistics']) {
      expect(registry.split(`"${resource}",`)).toHaveLength(2)
      expect(baseline).not.toContain(resource)
    }
    const snapshot = read('frontend/scripts/route-snapshot.txt')
    expect(snapshot).toContain('GET\t/api/v1/erp/page-view/stats/by-day\t')
    expect(snapshot).toContain('GET\t/api/v1/erp/color-cards/statistics/daily\t')
  })

  it('grants each read key to the same role cohort as the resource it feeds', () => {
    const matrix = read('backend/src/services/init_service_ops/permission.rs')
    const roles = [...matrix.matchAll(/^ {16}"([a-z_]+)",$/gm)].map((match) => match[1]!)
    const has = (role: string, resource: string) =>
      new RegExp(`\\("${resource}", "[^"]+"\\)`).test(roleBlock(matrix, role))
    // 色卡日统计区块需要 statistics:read 与 color-cards:read 同时成立；
    // 缺前者则拿到色卡读权的岗位仍看不到统计区块，故两者必须同批授予。
    const colorCardRoles = roles.filter((role) => has(role, 'color-cards'))
    expect(colorCardRoles.length).toBeGreaterThan(0)
    for (const role of colorCardRoles) expect(has(role, 'statistics'), role).toBe(true)
    // 页面访问统计与 BI 分析读面同批授予，保证分析岗位不因新资源码被挡在 403。
    const biReadRoles = roles.filter((role) =>
      roleBlock(matrix, role).includes('("bi-analysis", "read")'),
    )
    expect(biReadRoles.length).toBeGreaterThan(0)
    for (const role of biReadRoles) expect(has(role, 'page-view'), role).toBe(true)
    // 通配岗位已覆盖新资源码，不重复登记授权行。
    expect(roleBlock(matrix, 'data_analyst')).toContain('("bi-analysis", "*")')
    expect(roleBlock(matrix, 'data_analyst')).not.toContain('("page-view", "read")')
  })

  it('relies on the idempotent seed matrix replay for existing databases', () => {
    // 存量库补授走 init 的逐条对账重放，而不是另写一条与种子表双份维护的迁移。
    const matrix = read('backend/src/services/init_service_ops/permission.rs')
    expect(matrix).toContain('逐条对账')
    expect(matrix).toContain('("statistics", "read")')
    expect(matrix).toContain('("page-view", "read")')
  })

  it('registers both pages and matching non-empty Chinese/English labels', () => {
    const pages = JSON.parse(read('miniapp/src/pages.json')).pages as Array<{ path: string }>
    for (const name of ['index', 'ranking'])
      expect(pages.some((page) => page.path === `features/data-center/pages/${name}/index`)).toBe(
        true,
      )
    expect(Object.keys(dictionaries['en-US'].dataCenter).sort()).toEqual(
      Object.keys(dictionaries['zh-CN'].dataCenter).sort(),
    )
    const keys: MessageKey[] = [
      'workspace.dataCenter',
      ...Object.keys(dictionaries['zh-CN'].dataCenter).map(
        (leaf) => `dataCenter.${leaf}` as MessageKey,
      ),
    ]
    for (const key of keys) {
      expect(createTranslator('zh-CN')(key).trim().length).toBeGreaterThan(0)
      expect(createTranslator('en-US')(key).trim().length).toBeGreaterThan(0)
    }
  })
})
