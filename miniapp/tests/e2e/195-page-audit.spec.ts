import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { withMiniProgram } from './automator'

// Task 10 运行时审计夹具：静态逐页台账必须先有，运行时可达性验收在 Task 12 用真实后端与开发者工具产出。
// 全局约束禁止跳过用例，因此缺少 MINIAPP_AUTOMATOR_WS 时直接硬失败，不降级为假绿。

const repoRoot = resolve(import.meta.dirname, '../../..')
const normalize = (path: string) => path.replace(/\/+/g, '/').replace(/^\/|\/$/g, '')

const pagesJson = JSON.parse(readFileSync(resolve(repoRoot, 'miniapp/src/pages.json'), 'utf8'))
const auditText = readFileSync(resolve(repoRoot, 'docs/plans/miniapp-phase4-page-audit.md'), 'utf8')
const declaredPages = pagesJson.pages.map((page: { path: string }) => normalize(page.path))

// 只取「逐页审计」表的数据行：跳过表头与分隔行，不把计数口径表当作逐页记录。
const auditLines = (auditText.split('## 逐页审计')[1] ?? '')
  .split('\n')
  .filter((line) => line.startsWith('| ') && !line.startsWith('| page_path'))
  .filter((line) => !/^\|\s*-{3}/.test(line))

const auditRows = auditLines.map((line) => line.slice(1, line.indexOf('|', 1)).trim())

describe('miniapp 195-page audit runtime harness', () => {
  it('keeps every audit row NOT ACCEPTED while runtime evidence is pending', () => {
    expect(auditRows.length).toBeGreaterThan(0)
    for (const path of auditRows) {
      expect(path).not.toBe('')
    }
    for (const line of auditLines) {
      expect(line).toContain('NOT ACCEPTED')
    }
  })

  it('requires developer-tools automation before accepting page reachability', async () => {
    if (!process.env.MINIAPP_AUTOMATOR_WS) {
      throw new Error(
        'MINIAPP_RUNTIME_EVIDENCE_REQUIRED: 195 页审计的可达性验收需要本机已登录微信开发者工具与真实后端，缺少 MINIAPP_AUTOMATOR_WS 不得宣称通过',
      )
    }

    await withMiniProgram(async (miniProgram) => {
      for (const path of declaredPages) {
        const page = await miniProgram.reLaunch(`/${path}`)
        expect(page?.path).toContain(path)
      }
    })
  })
})
