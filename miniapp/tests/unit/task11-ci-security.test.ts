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

  it('uses the public top-level readiness endpoint', () => {
    const backendScript = readRepoFile('scripts/ci/start-miniapp-e2e-backend.sh')
    const runner = readRepoFile('miniapp/tests/e2e/run.mjs')

    expect(backendScript).toContain('"$BACKEND_URL/health/readiness"')
    expect(backendScript).not.toContain('"$BACKEND_URL/api/v1/erp/health/readiness"')
    expect(runner).toContain("new URL('/health/readiness'")
    expect(backendScript).toContain("body.status === 'healthy' || body.status === 'degraded'")
    expect(runner).toContain("body.status !== 'healthy' && body.status !== 'degraded'")
    expect(backendScript).toContain("-H 'X-Requested-With: XMLHttpRequest'")
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const configStep = workflow.match(
      /- name: 校验运行时 E2E 配置\r?\n([\s\S]*?)(?=\r?\n {6}- )/,
    )?.[1]
    expect(workflow).not.toMatch(/INIT_TOKEN:\s*[^\n]+/)
    expect(configStep).toContain('INIT_TOKEN=$initToken')
    expect(configStep).toContain("[guid]::NewGuid().ToString('N')")
    expect(workflow).toContain('node scripts/ci/start-miniapp-automator.mjs')
    expect(workflow).toContain('--cleanup --cli $env:WECHAT_DEVTOOLS_CLI')
    expect(workflow).not.toContain('2ca4252ffa87560ea1fd48b913e45179')
    expect(workflow).not.toContain('--appid touristappid')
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
      '.github/workflows/miniapp-e2e.yml',
    ]) {
      const workflow = readRepoFile(path)
      expect(workflow).toContain(
        'HEAD_SHA: ${{ github.event.pull_request.head.sha || github.sha }}',
      )
    }
  })

  it('triggers runtime E2E when the step summary script changes', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const pullRequestPaths = workflow.match(
      /[ ]{2}pull_request:\r?\n[ ]{4}paths:\r?\n([\s\S]*?)(?=\r?\n[ ]{2}workflow_dispatch:)/,
    )?.[1]

    expect(pullRequestPaths).toContain('scripts/ci/miniapp-write-step-summary.mjs')
  })

  it('triggers both miniapp workflows for starter-only changes', () => {
    for (const path of [
      '.github/workflows/miniapp-checks.yml',
      '.github/workflows/miniapp-e2e.yml',
    ]) {
      const workflow = readRepoFile(path)
      expect(workflow).toContain('scripts/ci/start-miniapp-automator.mjs')
      const pullRequestPaths = workflow.match(
        /[ ]{2}pull_request:\r?\n[ ]{4}paths:\r?\n([\s\S]*?)(?=\r?\n[ ]{2}(?:push|workflow_dispatch):)/,
      )?.[1]
      expect(pullRequestPaths).toContain('scripts/ci/start-miniapp-automator.mjs')
    }
  })

  it('runs automator behavior tests on Windows before installing the real IDE', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const installIndex = workflow.indexOf('- name: 安装小程序依赖')
    const testIndex = workflow.indexOf('- name: 验证 Windows automator 启动器')
    const ideIndex = workflow.indexOf('- name: 安装微信开发者工具')

    expect(installIndex).toBeGreaterThanOrEqual(0)
    expect(testIndex).toBeGreaterThan(installIndex)
    expect(ideIndex).toBeGreaterThan(testIndex)
    expect(workflow).toContain(
      'npm --prefix miniapp run test:run -- tests/unit/automator-startup.test.ts tests/unit/devtools-login.test.ts',
    )
    expect(workflow).toContain('$cleanupExitCode = $LASTEXITCODE')
    expect(workflow).toContain('throw "automator/IDE 清理失败，退出码：$cleanupExitCode"')
  })

  it('uses the Windows runner PostgreSQL service instead of Linux Docker images', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')

    expect(workflow).toContain("$service = 'postgresql-x64-17'")
    expect(workflow).toContain('Set-Service -Name $service -StartupType Manual')
    expect(workflow).toContain('Start-Service -Name $service')
    expect(workflow).toContain('bingxi_miniapp_test')
    expect(workflow).not.toContain('docker run')
    expect(workflow).not.toContain('postgres:16')
  })

  it('discovers the installed devtools CLI and exports it to later steps', () => {
    const script = readRepoFile('scripts/ci/install-wechat-devtools.ps1')

    expect(script).toContain('function Find-DevtoolsCli')
    expect(script).toContain("Get-ChildItem -LiteralPath $root -Filter 'cli.bat'")
    expect(script).toContain('WECHAT_DEVTOOLS_CLI=$cliPath')
    expect(script).toContain('$env:GITHUB_ENV')
  })

  it('uploads E2E result artifacts only after a successful sensitive-information scan', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const scanStep = workflow.match(
      /- name: 脱敏并强制扫描 E2E 制品\r?\n([\s\S]*?)(?=\r?\n {6}- )/,
    )?.[1]
    const uploadStep = workflow
      .slice(workflow.indexOf('name: miniapp-e2e-results') - 200)
      .split(/\r?\n {6}- /, 1)[0]

    const configStep = workflow.match(
      /- name: 校验运行时 E2E 配置\r?\n([\s\S]*?)(?=\r?\n {6}- )/,
    )?.[1]
    expect(configStep).toContain('id: config')
    expect(scanStep).toContain('id: scan_artifacts')
    expect(scanStep).toContain('if: always()')
    expect(uploadStep).toContain(
      "if: always() && steps.config.outcome == 'success' && steps.scan_artifacts.outcome == 'success'",
    )
    expect(uploadStep).not.toMatch(/\r?\n {8}if: always\(\)\r?\n/)
    expect(workflow).not.toContain('miniapp/test-results/.devtools-login-raw.log')
    expect(workflow).toContain('miniapp/test-results/e2e.json')
    expect(workflow).toContain('miniapp/test-results/exit-code.txt')
  })

  it('uploads only the one-time login QR and always cleans the login process', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const qrUpload = workflow
      .slice(workflow.indexOf('- name: 上传一次性登录二维码'))
      .split(/\r?\n {6}- /, 1)[0]

    expect(qrUpload).toContain('name: miniapp-devtools-login-qr')
    expect(qrUpload).toContain('path: miniapp/test-results/devtools-login-qr.*')
    expect(qrUpload).toContain('retention-days: 1')
    expect(qrUpload).not.toContain('devtools-login.log')
    expect(qrUpload).not.toContain('.devtools-login-raw.log')
    expect(workflow).toContain('start-miniapp-devtools-login.mjs start')
    expect(workflow).toContain('start-miniapp-devtools-login.mjs wait')
    expect(workflow).toContain('start-miniapp-devtools-login.mjs cleanup')
    expect(workflow).toContain('start --cli "$env:WECHAT_DEVTOOLS_CLI"')
    expect(workflow).toContain('wait --cli "$env:WECHAT_DEVTOOLS_CLI"')
    expect(workflow).toContain('--timeout-ms 120000')
    expect(workflow).toContain('--results "$env:GITHUB_WORKSPACE/miniapp/test-results"')
  })

  it('requires a dedicated real test appid for automator E2E', () => {
    const workflow = readRepoFile('.github/workflows/miniapp-e2e.yml')
    const configStep = workflow.match(
      /- name: 校验运行时 E2E 配置\r?\n([\s\S]*?)(?=\r?\n {6}- )/,
    )?.[1]

    expect(configStep).toContain("$appId -notmatch '^wx[0-9a-fA-F]{16}$'")
    expect(configStep).toContain('touristappid 不能运行 automator E2E')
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
