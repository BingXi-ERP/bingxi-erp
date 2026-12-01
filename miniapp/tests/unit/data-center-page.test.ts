import { existsSync, readFileSync } from 'node:fs'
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

  it('registers the two URL-derived resources and removes their obsolete debt exemptions', () => {
    const registry = read('backend/src/services/init_service.rs')
      .split('pub const PERMISSION_RESOURCES:')[1]!
      .split('];')[0]!
    const baseline = read('backend/tests/resource_key_baseline.txt').split('\n')
    for (const resource of ['page-view', 'statistics']) {
      expect(registry).toContain(`"${resource}"`)
      expect(baseline).not.toContain(resource)
    }
    const snapshot = read('frontend/scripts/route-snapshot.txt')
    expect(snapshot).toContain('GET\t/api/v1/erp/page-view/stats/by-day\t')
    expect(snapshot).toContain('GET\t/api/v1/erp/color-cards/statistics/daily\t')
  })

  it('grants only the two targeted read keys in the seed matrix', () => {
    const matrix = read('backend/src/services/init_service_ops/permission.rs')
    const grants = [...matrix.matchAll(/\("(page-view|statistics)", "([^"]+)"\)/g)]
    expect(grants.map((match) => [match[1], match[2]]).sort()).toEqual([
      ['page-view', 'read'],
      ['statistics', 'read'],
    ])
    expect(roleBlock(matrix, 'data_analyst')).toContain('("page-view", "read")')
    expect(roleBlock(matrix, 'sales_manager')).toContain('("statistics", "read")')
    expect(roleBlock(matrix, 'sales_manager')).toContain('("color-cards", "*")')
  })

  it('registers a pending migration for existing databases with no write grants or denial overwrite', () => {
    const file = 'backend/migration/src/domain/data_center_read_grant.rs'
    expect(existsSync(root(file))).toBe(true)
    const migration = read(file)
    expect(migration).toContain("('data_analyst', 'page-view', 'read')")
    expect(migration).toContain("('sales_manager', 'statistics', 'read')")
    expect(migration).toContain('rp.resource_id IS NULL')
    expect(migration).toContain('NOT EXISTS')
    expect(migration).not.toContain('ON CONFLICT')
    expect(migration).not.toContain('UPDATE role_permissions')
    expect(migration).toContain('RETURNING id')
    expect(migration).toContain('data_center_read_grant_records')
    expect(read('backend/migration/src/domain/mod.rs')).toContain('pub mod data_center_read_grant;')
    expect(read('backend/migration/src/lib.rs')).toContain(
      'Box::new(domain::data_center_read_grant::Migration)',
    )
  })

  it('registers both pages and matching non-empty Chinese/English labels', () => {
    const pages = JSON.parse(read('miniapp/src/pages.json')).pages as Array<{ path: string }>
    for (const name of ['index', 'ranking'])
      expect(pages.some((page) => page.path === `features/data-center/pages/${name}/index`)).toBe(true)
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
