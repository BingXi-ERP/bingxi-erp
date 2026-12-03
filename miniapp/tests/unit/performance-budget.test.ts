import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

// Task 11 性能预算契约：门禁口径与预算台账必须一致，不允许把预算改小后仍按旧台账放行。
const read = (file: string) =>
  readFileSync(resolve(process.cwd(), '..', file), 'utf8').replace(/\r\n/g, '\n')

const checks = read('scripts/ci/miniapp-checks.sh')
const pagesJson = JSON.parse(read('miniapp/src/pages.json'))
const securityAudit = read('docs/plans/miniapp-phase4-security-audit.md')

const declaredPages = pagesJson.pages.map((page: { path: string }) => page.path)

describe('miniapp performance budget contract', () => {
  it('keeps the package size gate at the 2048KB acceptance budget', () => {
    expect(checks).toContain(
      'record_gate size node scripts/ci/miniapp-check-size.mjs miniapp/dist/build/mp-weixin 2048',
    )
  })

  it('keeps the page count within the 195-page acceptance budget', () => {
    expect(new Set(declaredPages).size).toBe(declaredPages.length)
    expect(declaredPages.length).toBeLessThanOrEqual(195)
  })

  it('records the measured package size against the same budget in the audit ledger', () => {
    const match = securityAudit.match(/MINIAPP_SIZE totalKb=(\d+) limitKb=2048/)
    expect(match).not.toBeNull()
    expect(Number(match?.[1])).toBeLessThanOrEqual(2048)
  })
})
