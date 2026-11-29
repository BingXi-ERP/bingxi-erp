import { spawn, spawnSync } from 'node:child_process'
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { createConnection, createServer, type Server } from 'node:net'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

const repoRoot = resolve(import.meta.dirname, '../../..')
const starterPath = join(repoRoot, 'scripts/ci/start-miniapp-automator.mjs')
const profileId = '0123456789abcdef0123456789abcdef'
const fakeCliSource = `#!/usr/bin/env node
const fs = require('node:fs')
const path = require('node:path')
const args = process.argv.slice(2)
fs.appendFileSync(process.env.FAKE_CLI_LOG, JSON.stringify(args) + '\\n')
if (args[0] === '--lang' && args.includes('--debug')) {
  console.log('[info] userDirPath ' + process.env.FAKE_PROFILE_DIR)
  console.log('[info] installPath ' + process.env.FAKE_INSTALL_PATH)
  console.log('[info] appPath ' + process.env.FAKE_APP_PATH)
  process.exit(Number(process.env.FAKE_DEBUG_EXIT || 0))
}
if (args[0] === 'auto') {
  if (process.env.FAKE_AUTO_EXIT) process.exit(Number(process.env.FAKE_AUTO_EXIT))
  if (process.env.FAKE_AUTO_HANG === '1') {
    setTimeout(() => process.exit(0), 30000)
  } else if (process.env.FAKE_AUTO_SKIP_SERVICE !== '1') {
    const child = require('node:child_process').spawn(
      process.execPath,
      [process.env.FAKE_SERVICE_PATH, process.env.FAKE_ACTUAL_AUTO_PORT],
      { detached: true, stdio: 'ignore' },
    )
    child.unref()
    const deadline = Date.now() + 2000
    const waitForService = () => {
      if (fs.existsSync(process.env.FAKE_SERVICE_READY)) {
        console.log(JSON.stringify({ autoPort: Number(process.env.FAKE_ACTUAL_AUTO_PORT) }))
        process.exit(0)
      }
      if (Date.now() >= deadline) process.exit(8)
      setTimeout(waitForService, 10)
    }
    waitForService()
  } else {
    console.log(JSON.stringify({ autoPort: Number(process.env.FAKE_ACTUAL_AUTO_PORT) }))
    process.exit(0)
  }
} else if (args[0] === 'quit') {
  if (process.env.FAKE_QUIT_EXIT) process.exit(Number(process.env.FAKE_QUIT_EXIT))
  if (process.env.FAKE_QUIT_STOP_AUTO !== '0' && fs.existsSync(process.env.FAKE_SERVICE_PID)) {
    process.kill(Number(fs.readFileSync(process.env.FAKE_SERVICE_PID, 'utf8').trim()))
    fs.rmSync(process.env.FAKE_SERVICE_PID, { force: true })
    fs.rmSync(process.env.FAKE_SERVICE_READY, { force: true })
  }
  process.exit(0)
} else {
  process.exit(99)
}
`

const fakeIdeSource = `#!/usr/bin/env node
const fs = require('node:fs')
const path = require('node:path')
fs.writeFileSync(process.env.FAKE_IDE_INVOCATION_LOG, JSON.stringify({
  argv: process.argv.slice(2),
  cwd: process.cwd(),
  electronRunAsNode: process.env.ELECTRON_RUN_AS_NODE ?? null,
}))
if (process.env.FAKE_IDE_EXIT === '1') process.exit(3)
const countFile = process.env.FAKE_IDE_LAUNCH_COUNT
const count = fs.existsSync(countFile) ? Number(fs.readFileSync(countFile, 'utf8')) + 1 : 1
fs.writeFileSync(countFile, String(count))
if (process.env.FAKE_IDE_MIGRATE === '1' && count === 1) {
  fs.writeFileSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide-status'), 'Off')
  console.log('[devtools] migrated user data from legacy temp-derived path')
  setInterval(() => {}, 1000)
} else {
const writePort = () => {
  if (process.env.FAKE_WRITE_IDE !== '0') {
    fs.writeFileSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide'), process.env.FAKE_IDE_PORT)
  }
}
const delay = Number(process.env.FAKE_IDE_WRITE_DELAY_MS || 0)
if (delay > 0) setTimeout(writePort, delay)
else writePort()
setInterval(() => {}, 1000)
}
`

const fakeServiceSource = `#!/usr/bin/env node
const fs = require('node:fs')
const net = require('node:net')
fs.writeFileSync(process.env.FAKE_SERVICE_PID, String(process.pid))
const server = net.createServer(socket => socket.end())
server.listen(Number(process.argv[2]), '127.0.0.1', () => {
  fs.writeFileSync(process.env.FAKE_SERVICE_READY, 'ready')
})
`

interface Fixture {
  root: string
  project: string
  results: string
  profile: string
  cli: string
  ideExecutable: string
  ideInvocationLog: string
  log: string
  autoPort: number
  actualAutoPort: number
  servicePath: string
  servicePid: string
  serviceReady: string
  env: NodeJS.ProcessEnv
}

let fixture: Fixture
let ideServer: Server | undefined
let ideHttpStatus = 200
let ideHttpHang = false
let expectedProject = ''

async function listen(server: Server): Promise<number> {
  await new Promise<void>((resolveListen, reject) => {
    server.once('error', reject)
    server.listen(0, '127.0.0.1', () => resolveListen())
  })
  const address = server.address()
  if (!address || typeof address === 'string') throw new Error('Missing test server port')
  return address.port
}

async function freePort(): Promise<number> {
  const server = createServer()
  const port = await listen(server)
  await new Promise<void>((resolveClose, reject) => {
    server.close((error) => (error ? reject(error) : resolveClose()))
  })
  return port
}

function canConnect(port: number): Promise<boolean> {
  return new Promise((resolveConnect) => {
    const socket = createConnection({ host: '127.0.0.1', port })
    const timer = setTimeout(() => {
      socket.destroy()
      resolveConnect(false)
    }, 300)
    socket.once('connect', () => {
      clearTimeout(timer)
      socket.destroy()
      resolveConnect(true)
    })
    socket.once('error', () => {
      clearTimeout(timer)
      resolveConnect(false)
    })
  })
}

interface RunStarterOptions {
  discoverIde?: boolean
  ideExecutable?: string
}

async function runStarter(
  extraEnv: NodeJS.ProcessEnv = {},
  extraArgs: string[] = [],
  options: RunStarterOptions = {},
) {
  ideHttpStatus = Number(extraEnv.FAKE_OPEN_STATUS ?? 200)
  ideHttpHang = extraEnv.FAKE_OPEN_HANG === '1'
  expectedProject = fixture.project
  const ideArgs = options.discoverIde
    ? []
    : ['--ide-executable', options.ideExecutable ?? fixture.ideExecutable]
  const child = spawn(
    process.execPath,
    [
      starterPath,
      '--cli',
      fixture.cli,
      ...ideArgs,
      '--project',
      fixture.project,
      '--results',
      fixture.results,
      '--auto-port',
      String(fixture.autoPort),
      '--open-timeout-ms',
      '2000',
      '--ide-timeout-ms',
      '2000',
      '--ide-warmup-ms',
      '200',
      '--auto-timeout-ms',
      '3000',
      '--poll-ms',
      '25',
      ...extraArgs,
    ],
    {
      cwd: repoRoot,
      env: { ...fixture.env, ...extraEnv },
      stdio: ['ignore', 'pipe', 'pipe'],
    },
  )
  let stdout = ''
  let stderr = ''
  child.stdout.setEncoding('utf8')
  child.stderr.setEncoding('utf8')
  child.stdout.on('data', (chunk: string) => {
    stdout += chunk
  })
  child.stderr.on('data', (chunk: string) => {
    stderr += chunk
  })
  const timer = setTimeout(() => child.kill(), 35000)
  const status = await new Promise<number | null>((resolveStatus, reject) => {
    child.once('error', reject)
    child.once('close', (code) => resolveStatus(code))
  }).finally(() => clearTimeout(timer))
  const result = { status, stdout, stderr }
  const debugLog = join(fixture.results, 'devtools-debug.log')
  if (result.status !== 0 && existsSync(debugLog)) {
    result.stderr += `\n${readFileSync(debugLog, 'utf8')}`
  }
  const openLog = join(fixture.results, 'ide-open.log')
  if (result.status !== 0 && existsSync(openLog)) {
    result.stderr += `\n${readFileSync(openLog, 'utf8')}`
  }
  const processLog = join(fixture.results, 'ide-process.log')
  if (result.status !== 0 && existsSync(processLog)) {
    result.stderr += `\n${readFileSync(processLog, 'utf8')}`
  }
  const retryLog = join(fixture.results, 'ide-process-retry.log')
  if (result.status !== 0 && existsSync(retryLog)) {
    result.stderr += `\n${readFileSync(retryLog, 'utf8')}`
  }
  if (result.status !== 0 && existsSync(String(fixture.env.FAKE_IDE_LAUNCH_COUNT))) {
    result.stderr += `\nIDE launch count: ${readFileSync(String(fixture.env.FAKE_IDE_LAUNCH_COUNT), 'utf8')}`
  }
  const httpLog = join(fixture.root, 'fake-ide-http.log')
  if (result.status !== 0 && existsSync(httpLog)) {
    result.stderr += `\n${readFileSync(httpLog, 'utf8')}`
  }
  return result
}

function readCalls(): string[][] {
  const logPath = join(fixture.root, 'fake-cli.log')
  if (!existsSync(logPath)) return []
  return readFileSync(logPath, 'utf8')
    .split(/\r?\n/)
    .filter(Boolean)
    .map((line) => JSON.parse(line) as string[])
}

function readIdeInvocation() {
  return JSON.parse(readFileSync(fixture.ideInvocationLog, 'utf8')) as {
    argv: string[]
    cwd: string
    electronRunAsNode: string | null
  }
}

function cleanup(extraEnv: NodeJS.ProcessEnv = {}) {
  if (!existsSync(starterPath)) return null
  return spawnSync(
    process.execPath,
    [
      starterPath,
      '--cleanup',
      '--cli',
      fixture.cli,
      '--results',
      fixture.results,
      '--cleanup-timeout-ms',
      '3000',
    ],
    {
      cwd: repoRoot,
      env: { ...fixture.env, ...extraEnv },
      encoding: 'utf8',
      timeout: 7000,
    },
  )
}

function forceStopService() {
  if (!existsSync(fixture.servicePid)) return
  const pid = Number(readFileSync(fixture.servicePid, 'utf8').trim())
  try {
    process.kill(pid)
  } catch (error) {
    if (!(error instanceof Error) || !('code' in error) || error.code !== 'ESRCH') {
      throw error
    }
  }
}

async function closeIdeServer() {
  if (!ideServer) return
  await new Promise<void>((resolveClose, reject) => {
    ideServer?.close((error) => (error ? reject(error) : resolveClose()))
  })
  ideServer = undefined
}

beforeEach(async () => {
  const root = mkdtempSync(join(tmpdir(), 'miniapp automator '))
  const project = join(root, 'project with spaces')
  const results = join(root, 'results with spaces')
  const profile = join(root, '微信开发者工具', 'User Data', profileId, 'Default')
  const installPath = join(root, 'Wechat DevTools Custom')
  const cliSource = join(root, 'fake-cli.cjs')
  const ideSource = join(root, 'fake-ide.cjs')
  const servicePath = join(root, 'fake-service.cjs')
  const servicePid = join(root, 'fake-service.pid')
  const serviceReady = join(root, 'fake-service.ready')
  const ideInvocationLog = join(root, 'fake-ide-invocation.json')
  const ideLaunchCount = join(root, 'fake-ide-launch-count')
  const cli = process.platform === 'win32' ? join(root, 'fake-cli.cmd') : join(root, 'fake-cli')
  const ideName =
    process.platform === 'win32' ? 'custom ide executable.cmd' : 'custom ide executable'
  const ideExecutable = join(installPath, ideName)
  const log = join(root, 'fake-cli.log')
  const autoPort = await freePort()
  let actualAutoPort = await freePort()
  while (actualAutoPort === autoPort) actualAutoPort = await freePort()
  mkdirSync(installPath, { recursive: true })
  writeFileSync(cliSource, fakeCliSource)
  writeFileSync(ideSource, fakeIdeSource)
  writeFileSync(servicePath, fakeServiceSource)
  if (process.platform === 'win32') {
    writeFileSync(cli, `@echo off\r\n"${process.execPath}" "${cliSource}" %*\r\n`)
    writeFileSync(ideExecutable, `@echo off\r\n"${process.execPath}" "${ideSource}" %*\r\n`)
  } else {
    writeFileSync(cli, `#!/bin/sh\nexec "${process.execPath}" "${cliSource}" "$@"\n`)
    writeFileSync(ideExecutable, `#!/bin/sh\nexec "${process.execPath}" "${ideSource}" "$@"\n`)
    chmodSync(cli, 0o755)
    chmodSync(ideExecutable, 0o755)
  }
  ideServer = createServer((socket) => {
    socket.once('data', (data) => {
      writeFileSync(join(root, 'fake-ide-http.log'), String(data))
      if (ideHttpHang) return
      const requestLine = String(data).split('\r\n')[0] ?? ''
      const requestUrl = new URL(requestLine.split(' ')[1] ?? '/', 'http://127.0.0.1')
      const validRequest =
        requestUrl.pathname === '/v2/open' &&
        requestUrl.searchParams.get('project') === expectedProject
      const status = !validRequest ? 400 : ideHttpStatus
      const reason = status === 200 ? 'OK' : 'Bad Request'
      const body = status === 200 ? '{}' : 'invalid project open request'
      socket.write(
        `HTTP/1.1 ${status} ${reason}\r\nContent-Type: application/json\r\nContent-Length: ${Buffer.byteLength(body)}\r\nConnection: close\r\n\r\n${body}`,
      )
      socket.end()
    })
  })
  const idePort = await listen(ideServer)
  fixture = {
    root,
    project,
    results,
    profile,
    cli,
    ideExecutable,
    ideInvocationLog,
    log,
    autoPort,
    actualAutoPort,
    servicePath,
    servicePid,
    serviceReady,
    env: {
      ...process.env,
      FAKE_CLI_LOG: log,
      FAKE_PROFILE_DIR: profile,
      FAKE_INSTALL_PATH: installPath,
      FAKE_APP_PATH: ideName,
      FAKE_IDE_INVOCATION_LOG: ideInvocationLog,
      FAKE_IDE_LAUNCH_COUNT: ideLaunchCount,
      FAKE_IDE_PORT: String(idePort),
      FAKE_SERVICE_PATH: servicePath,
      FAKE_SERVICE_PID: servicePid,
      FAKE_SERVICE_READY: serviceReady,
      FAKE_AUTO_PORT: String(autoPort),
      FAKE_ACTUAL_AUTO_PORT: String(actualAutoPort),
    },
  }
})

afterEach(async () => {
  await closeIdeServer()
  cleanup()
  forceStopService()
  rmSync(fixture.root, { recursive: true, force: true })
})

describe('automator startup command', () => {
  it('opens the IDE, verifies its port, then starts automator with the exact project path', async () => {
    const result = await runStarter()

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
    const calls = readCalls()
    expect(calls.map(([command]) => command)).toEqual(['--lang', 'auto'])
    expect(calls[1]).toEqual([
      'auto',
      '--project',
      fixture.project,
      '--auto-port',
      expect.any(String),
    ])
    expect(readFileSync(join(fixture.profile, '.ide-status'), 'utf8')).toBe('On')
    expect(existsSync(join(fixture.results, 'automator.pid'))).toBe(false)
    const invocation = readIdeInvocation()
    expect(invocation.argv).toEqual([
      '--cli',
      '--remote-port',
      expect.stringMatching(/^\d+$/),
      '--enable-service-port',
      '--ide-http-port',
      expect.stringMatching(/^\d+$/),
      '--disable-gpu',
    ])
    expect(Number(invocation.argv[2])).not.toBe(Number(invocation.argv[5]))
    expect(Number(invocation.argv[5])).not.toBe(Number(fixture.env.FAKE_IDE_PORT))
    expect(invocation.cwd).toBe(`${dirname(fixture.profile)}Default`)
    expect(invocation.electronRunAsNode).toBeNull()
    const requestLine =
      readFileSync(join(fixture.root, 'fake-ide-http.log'), 'utf8').split('\r\n')[0] ?? ''
    const requestUrl = new URL(requestLine.split(' ')[1] ?? '/', 'http://127.0.0.1')
    expect(requestUrl.pathname).toBe('/v2/open')
    expect([...requestUrl.searchParams.keys()]).toEqual(['project'])
    expect(requestUrl.searchParams.get('project')).toBe(fixture.project)
  })

  it('re-enables the service port after first-run user data migration', async () => {
    const result = await runStarter({ FAKE_IDE_MIGRATE: '1' }, ['--ide-timeout-ms', '15000'])

    expect(result.status, result.stderr).toBe(0)
    expect(readFileSync(String(fixture.env.FAKE_IDE_LAUNCH_COUNT), 'utf8')).toBe('2')
    expect(readFileSync(join(fixture.profile, '.ide-status'), 'utf8')).toBe('On')
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
  }, 40000)

  it('discovers a custom-named IDE from a relative appPath under installPath', async () => {
    const result = await runStarter({}, [], { discoverIde: true })

    expect(result.status, result.stderr).toBe(0)
    expect(readIdeInvocation().argv).toContain('--enable-service-port')
  })

  it('resolves a relative appPath when installPath points to resources/app.asar', async () => {
    const installPath = String(fixture.env.FAKE_INSTALL_PATH)
    const result = await runStarter(
      {
        FAKE_INSTALL_PATH: join(installPath, 'resources', 'app.asar'),
        FAKE_APP_PATH:
          process.platform === 'win32' ? 'custom ide executable.cmd' : 'custom ide executable',
      },
      [],
      { discoverIde: true },
    )

    expect(result.status, result.stderr).toBe(0)
    expect(readIdeInvocation().argv).toContain('--enable-service-port')
  })

  it('discovers an absolute appPath outside installPath', async () => {
    const otherInstall = join(fixture.root, 'other install')
    const otherIde = join(otherInstall, 'renamed ide.cmd')
    mkdirSync(otherInstall, { recursive: true })
    if (process.platform === 'win32') {
      writeFileSync(
        otherIde,
        `@echo off\r\n"${process.execPath}" "${join(fixture.root, 'fake-ide.cjs')}" %*\r\n`,
      )
    } else {
      writeFileSync(
        otherIde,
        `#!/bin/sh\nexec "${process.execPath}" "${join(fixture.root, 'fake-ide.cjs')}" "$@"\n`,
      )
      chmodSync(otherIde, 0o755)
    }

    const result = await runStarter({ FAKE_APP_PATH: otherIde }, [], { discoverIde: true })

    expect(result.status, result.stderr).toBe(0)
    expect(readIdeInvocation().argv).toContain('--enable-service-port')
  })

  it('does not resolve a relative appPath from the CLI directory', async () => {
    const decoyName = process.platform === 'win32' ? 'decoy ide.cmd' : 'decoy ide'
    const decoy = join(fixture.root, decoyName)
    if (process.platform === 'win32') {
      writeFileSync(
        decoy,
        `@echo off\r\n"${process.execPath}" "${join(fixture.root, 'fake-ide.cjs')}" %*\r\n`,
      )
    } else {
      writeFileSync(
        decoy,
        `#!/bin/sh\nexec "${process.execPath}" "${join(fixture.root, 'fake-ide.cjs')}" "$@"\n`,
      )
      chmodSync(decoy, 0o755)
    }

    const result = await runStarter(
      {
        FAKE_INSTALL_PATH: join(String(fixture.env.FAKE_INSTALL_PATH), 'resources', 'app.asar'),
        FAKE_APP_PATH: decoyName,
      },
      [],
      { discoverIde: true },
    )

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('定位 IDE')
    expect(existsSync(join(fixture.results, 'ide.pid'))).toBe(false)
  })

  it('fails before spawning when the discovered IDE executable is missing', async () => {
    const result = await runStarter({ FAKE_APP_PATH: 'missing ide.exe' }, [], { discoverIde: true })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('定位 IDE')
    expect(existsSync(join(fixture.results, 'ide.pid'))).toBe(false)
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('clears ELECTRON_RUN_AS_NODE before spawning the IDE', async () => {
    const result = await runStarter({ ELECTRON_RUN_AS_NODE: '1' })

    expect(result.status, result.stderr).toBe(0)
    expect(readIdeInvocation().electronRunAsNode).toBeNull()
  })

  it.runIf(process.platform === 'win32')(
    'spawns a native .exe directly even when its path contains cmd metacharacters',
    async () => {
      const nativeDirectory = join(fixture.root, 'native % executable')
      const nativeIde = join(nativeDirectory, 'custom ide.exe')
      mkdirSync(nativeDirectory, { recursive: true })
      copyFileSync(
        join(process.env.SystemRoot ?? 'C:/Windows', 'System32', 'whoami.exe'),
        nativeIde,
      )

      const result = await runStarter({}, [], { ideExecutable: nativeIde })

      expect(result.status).toBe(1)
      expect(result.stderr).toContain('提前退出')
      expect(existsSync(join(fixture.results, 'ide.pid'))).toBe(true)
      expect(existsSync(join(fixture.results, 'ide-process.log'))).toBe(true)
    },
  )

  it('fails without starting automator when the IDE open endpoint returns non-200', async () => {
    const result = await runStarter({ FAKE_OPEN_STATUS: '500' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('500')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('fails before opening the project when the IDE process exits early', async () => {
    const result = await runStarter({ FAKE_IDE_EXIT: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('提前退出')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('bounds a hanging IDE open request', async () => {
    const startedAt = Date.now()
    const result = await runStarter({ FAKE_OPEN_HANG: '1' })

    expect(result.status).toBe(1)
    expect(Date.now() - startedAt).toBeLessThan(5000)
    expect(result.stderr).toContain('超时')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('rejects a missing IDE port file', async () => {
    const result = await runStarter({ FAKE_WRITE_IDE: '0' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('.ide')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('rejects an IDE port file that is not connectable', async () => {
    const result = await runStarter({ FAKE_IDE_PORT: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('连接')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('waits for a transient empty IDE port file to finish writing', async () => {
    const result = await runStarter({ FAKE_IDE_WRITE_DELAY_MS: '150' })

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
  })

  it('accepts a successful short-lived cli auto command after the IDE port is ready', async () => {
    const result = await runStarter()

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
    expect(await canConnect(fixture.actualAutoPort)).toBe(true)
    expect(existsSync(fixture.servicePid)).toBe(true)
  })

  it('fails when cli auto returns a nonzero exit code', async () => {
    const result = await runStarter({ FAKE_AUTO_EXIT: '9' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('退出码 9')
    expect(existsSync(fixture.servicePid)).toBe(false)
  })

  it('bounds a hanging cli auto command', async () => {
    const result = await runStarter({ FAKE_AUTO_HANG: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('超时')
    expect(existsSync(fixture.servicePid)).toBe(false)
  })

  it('waits for the port when cli auto exits before the IDE starts listening', async () => {
    const result = await runStarter({ FAKE_AUTO_SKIP_SERVICE: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).not.toContain('提前退出')
    expect(result.stderr).toContain('未在')
  })

  it('verifies that cleanup stops the IDE service and removes its port file', async () => {
    const started = await runStarter()
    expect(started.status, started.stderr).toBe(0)
    await closeIdeServer()

    const cleaned = cleanup()

    expect(cleaned?.status, cleaned?.stderr).toBe(0)
    expect(readCalls().some(([command]) => command === 'quit')).toBe(true)
    expect(existsSync(fixture.servicePid)).toBe(false)
    expect(existsSync(join(fixture.profile, '.ide'))).toBe(false)
    expect(await canConnect(fixture.actualAutoPort)).toBe(false)
  })

  it('reports cleanup failure and preserves evidence when cli quit fails', async () => {
    const started = await runStarter()
    expect(started.status, started.stderr).toBe(0)

    const cleaned = cleanup({ FAKE_QUIT_EXIT: '7' })

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('退出码 7')
    expect(existsSync(fixture.servicePid)).toBe(true)
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
    expect(await canConnect(fixture.actualAutoPort)).toBe(true)
  })

  it('verifies the actual automator port instead of only the requested port', async () => {
    const started = await runStarter()
    expect(started.status, started.stderr).toBe(0)
    expect(fixture.actualAutoPort).not.toBe(fixture.autoPort)
    await closeIdeServer()

    const cleaned = cleanup({ FAKE_QUIT_STOP_AUTO: '0' })

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('清理未完成')
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
    expect(await canConnect(fixture.actualAutoPort)).toBe(true)
  })

  it('fails cleanup while the IDE port is still listening', async () => {
    const started = await runStarter()
    expect(started.status, started.stderr).toBe(0)

    const cleaned = cleanup()

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('清理未完成')
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
    expect(await canConnect(fixture.actualAutoPort)).toBe(false)
    expect(await canConnect(Number(fixture.env.FAKE_IDE_PORT))).toBe(true)
  })

  it('does not treat a non-refused probe error as a closed port', async () => {
    const started = await runStarter()
    expect(started.status, started.stderr).toBe(0)
    await closeIdeServer()
    const preload = join(fixture.root, 'unresolved-port.cjs')
    writeFileSync(
      preload,
      `const net = require('node:net')
const original = net.createConnection
net.createConnection = function (options, ...args) {
  if (Number(options?.port) === Number(process.env.FAKE_UNRESOLVED_PORT)) {
    const socket = new net.Socket()
    process.nextTick(() => {
      const error = new Error('injected timeout')
      error.code = 'ETIMEDOUT'
      socket.emit('error', error)
    })
    return socket
  }
  return original.call(this, options, ...args)
}
require('node:module').syncBuiltinESMExports()
`,
    )

    const cleaned = cleanup({
      FAKE_UNRESOLVED_PORT: String(fixture.env.FAKE_IDE_PORT),
      NODE_OPTIONS: `${process.env.NODE_OPTIONS ?? ''} --require "${preload.replaceAll('\\', '/')}"`,
    })

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('ETIMEDOUT')
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
  })
})
