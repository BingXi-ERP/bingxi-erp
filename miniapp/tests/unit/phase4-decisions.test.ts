import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const repoRoot = resolve(import.meta.dirname, '../../..')
const decisionsPath = resolve(repoRoot, 'docs/plans/miniapp-phase4-decisions.md')

describe('miniapp phase4 decision ledger', () => {
  it('requires an explicit ledger entry for every blocking phase4 decision', () => {
    const ledger = readFileSync(decisionsPath, 'utf8')
    const requiredItems = [
      '正式新 AppID',
      'TOTP',
      'access_token',
      '销售退货累计',
      'BI 利润字段',
      '真实支付回调',
      'RLS provisioning',
      '风险接受',
    ]

    for (const item of requiredItems) {
      expect(ledger, `阶段末裁定台账必须包含 ${item}`).toContain(item)
    }
    expect(ledger).toContain('BLOCKED')
    expect(ledger).not.toMatch(/批准已签署|授权已取得/)
  })
})
