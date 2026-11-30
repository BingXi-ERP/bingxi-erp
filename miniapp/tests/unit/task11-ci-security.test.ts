import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const repoRoot = resolve(import.meta.dirname, '../../..')

function readRepoFile(path: string): string {
  return readFileSync(resolve(repoRoot, path), 'utf8')
}

describe('Task 11 CI security regressions', () => {
  it('keeps initialization credentials outside the artifact directory', () => {
    const script = readRepoFile('scripts/ci/start-miniapp-e2e-backend.sh')

    expect(script).toContain('RUNNER_TEMP')
    expect(script).not.toContain('INIT_PAYLOAD_FILE="$RESULTS_DIR/init-request.json"')
    expect(script).toContain('trap cleanup_init_payload EXIT')
  })

  it('uses the public top-level readiness endpoint for local runtime E2E', () => {
    const backendScript = readRepoFile('scripts/ci/start-miniapp-e2e-backend.sh')
    const runner = readRepoFile('miniapp/tests/e2e/run.mjs')

    expect(backendScript).toContain('"$BACKEND_URL/health/readiness"')
    expect(backendScript).not.toContain('"$BACKEND_URL/api/v1/erp/health/readiness"')
    expect(runner).toContain("new URL('/health/readiness'")
    expect(backendScript).toContain("body.status === 'healthy' || body.status === 'degraded'")
    expect(runner).toContain("body.status !== 'healthy' && body.status !== 'degraded'")
    expect(backendScript).toContain("-H 'X-Requested-With: XMLHttpRequest'")
  })

  it('discovers the IDE executable and validates the project open response', () => {
    const starter = readRepoFile('scripts/ci/start-miniapp-automator.mjs')

    expect(starter).toContain('resolveIdeExecutable')
    expect(starter).toContain('installPath/appPath')
    expect(starter).toContain('--enable-service-port')
    expect(starter).toContain('--ide-http-port')
    expect(starter).toContain('--ide-warmup-ms')
    expect(starter).toContain('/v2/open?')
    expect(starter).toContain('new URLSearchParams({ project })')
    expect(starter).toContain('response.status !== 200')
    expect(starter).toContain('ide-process.log')
  })

  it('strips URLs from every WeChat reqwest error', () => {
    const service = readRepoFile('backend/src/services/wechat_miniapp_service.rs')
    const reqwestErrorMappings = (service.match(/map_err\(\|error\|[\s\S]*?\}\)\?/g) ?? []).filter(
      (mapping) => mapping.includes('微信'),
    )

    expect(reqwestErrorMappings).toHaveLength(9)
    for (const mapping of reqwestErrorMappings) {
      expect(mapping).toContain('error.without_url()')
    }
  })

  it('passes the PR head SHA to both step summaries', () => {
    for (const path of [
      '.github/workflows/miniapp-checks.yml',
      '.github/workflows/miniapp-windows-build.yml',
    ]) {
      const workflow = readRepoFile(path)
      expect(workflow).toContain(
        'HEAD_SHA: ${{ github.event.pull_request.head.sha || github.sha }}',
      )
    }
  })

  it('triggers Windows build for miniapp, backend and starter changes', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-windows-build.yml')
    const pullRequestPaths = workflow.match(
      /[ ]{2}pull_request:\r?\n[ ]{4}paths:\r?\n([\s\S]*?)(?=\r?\n[ ]{2}workflow_dispatch:)/,
    )?.[1]

    expect(pullRequestPaths).toContain('miniapp/**')
    expect(pullRequestPaths).toContain('backend/**')
    expect(pullRequestPaths).toContain('scripts/ci/start-miniapp-automator.mjs')
    expect(pullRequestPaths).toContain('.github/workflows/miniapp-windows-build.yml')
  })

  it('triggers both miniapp PR workflows for starter-only changes', () => {
    for (const path of [
      '.github/workflows/miniapp-checks.yml',
      '.github/workflows/miniapp-windows-build.yml',
    ]) {
      const workflow = readRepoFile(path)
      expect(workflow).toContain('scripts/ci/start-miniapp-automator.mjs')
      const pullRequestPaths = workflow.match(
        /[ ]{2}pull_request:\r?\n[ ]{4}paths:\r?\n([\s\S]*?)(?=\r?\n[ ]{2}(?:push|workflow_dispatch):)/,
      )?.[1]
      expect(pullRequestPaths).toContain('scripts/ci/start-miniapp-automator.mjs')
    }
  })

  it('runs automator behavior tests on Windows before building the backend', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-windows-build.yml')
    const installIndex = workflow.indexOf('- name: 安装小程序依赖')
    const testIndex = workflow.indexOf('- name: 验证 Windows automator 启动器行为')
    const rustIndex = workflow.indexOf('- name: 安装 Rust 工具链')
    const backendIndex = workflow.indexOf('- name: 在 Windows 构建真实后端')

    expect(installIndex).toBeGreaterThanOrEqual(0)
    expect(testIndex).toBeGreaterThan(installIndex)
    expect(rustIndex).toBeGreaterThan(testIndex)
    expect(backendIndex).toBeGreaterThan(rustIndex)
    expect(workflow).toContain(
      'npm --prefix miniapp run test:run -- tests/unit/automator-startup.test.ts',
    )
    expect(workflow).toContain('cargo build --locked --release --bin server --bin bingxi')
    expect(workflow).toContain('npm --prefix miniapp run build:mp-weixin')
  })

  it('keeps login-dependent runtime E2E out of PR CI', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-windows-build.yml')

    expect(workflow).toContain('name: 新小程序 Windows 构建检查')
    expect(workflow).not.toContain('install-wechat-devtools.ps1')
    expect(workflow).not.toContain('start-miniapp-e2e-backend.sh')
    expect(workflow).not.toMatch(/run:\s*node scripts\/ci\/start-miniapp-automator\.mjs/)
    expect(workflow).not.toContain('cli auto')
    expect(workflow).not.toContain('npm --prefix miniapp run test:e2e')
    expect(workflow).not.toContain('postgresql-x64-17')
    expect(workflow).not.toContain('miniapp-e2e-results')
    expect(workflow).not.toContain('devtools-login-qr')
    expect(workflow).not.toContain('等待测试微信扫码登录')
    expect(readRepoFile('scripts/ci/start-miniapp-automator.mjs')).toContain('cli auto')
    expect(readRepoFile('miniapp/tests/e2e/run.mjs')).toContain('MINIAPP_AUTOMATOR_WS')
  })

  it('discovers the installed devtools CLI for local runtime use', () => {
    const script = readRepoFile('scripts/ci/install-wechat-devtools.ps1')

    expect(script).toContain('function Find-DevtoolsCli')
    expect(script).toContain("Get-ChildItem -LiteralPath $root -Filter 'cli.bat'")
    expect(script).toContain('WECHAT_DEVTOOLS_CLI=$cliPath')
    expect(script).toContain('$env:GITHUB_ENV')
  })

  it('requires a dedicated test appid without claiming runtime acceptance', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-windows-build.yml')
    const configStep = workflow.match(
      /- name: 校验 Windows 构建配置\r?\n([\s\S]*?)(?=\r?\n {6}- )/,
    )?.[1]

    expect(configStep).toContain("$appId -notmatch '^wx[0-9a-fA-F]{16}$'")
    expect(configStep).toContain('touristappid 不能作为 Windows 运行时验收证据')
    expect(configStep).not.toContain('scope=password-and-denial-only')
  })

  it('uses a page-level denial test instead of opening the native authorization dialog', () => {
    const spec = readRepoFile('miniapp/tests/e2e/wechat-login.spec.ts')

    expect(spec).toContain("trigger('getphonenumber'")
    expect(spec).not.toContain('.tap()')
    expect(spec).toContain('does not complete real WeChat phone login')
    expect(spec).not.toContain('reaches workspace')
  })

  it('runs npm audit with a production severity gate in CI', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-checks.yml')
    const auditScript = readRepoFile('scripts/ci/miniapp-npm-audit.mjs')

    expect(workflow).toContain('scripts/ci/miniapp-npm-audit.mjs')
    expect(auditScript).toContain('--omit=dev')
    expect(auditScript).toContain('critical')
    expect(auditScript).toContain('high')
  })

  it('ignores generated E2E evidence and does not track a stale exit code', () => {
    const gitignore = readRepoFile('.gitignore')

    expect(gitignore).toContain('/miniapp/test-results/')
    expect(gitignore).toContain('/miniapp/tests/e2e/exit-code.txt')
    expect(() => readRepoFile('miniapp/tests/e2e/exit-code.txt')).toThrow()
  })
})
