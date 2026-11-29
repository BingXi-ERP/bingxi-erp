import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createConnection, createServer, type Server } from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

const repoRoot = resolve(import.meta.dirname, '../../..')
const starterPath = join(repoRoot, 'scripts/ci/start-miniapp-automator.mjs')
const profileId = '0123456789abcdef0123456789abcdef'
const fakeCliSource = `#!/usr/bin/env node
const fs = require('node:fs')
const net = require('node:net')
const path = require('node:path')
const args = process.argv.slice(2)
fs.appendFileSync(process.env.FAKE_CLI_LOG, JSON.stringify(args) + '\\n')
if (args.includes('--debug')) {
  console.log('[info] userDirPath ' + process.env.FAKE_PROFILE_DIR)
  process.exit(Number(process.env.FAKE_DEBUG_EXIT || 0))
}
if (args[0] === 'open') {
  if (process.env.FAKE_OPEN_HANG === '1') {
    setTimeout(() => process.exit(0), 30000)
  } else {
    if (process.env.FAKE_WRITE_IDE !== '0') {
      const idePath = path.join(process.env.FAKE_PROFILE_DIR, '.ide')
      const delay = Number(process.env.FAKE_IDE_WRITE_DELAY_MS || 0)
      if (delay > 0) {
        fs.writeFileSync(idePath, '')
        setTimeout(() => {
          fs.writeFileSync(idePath, process.env.FAKE_IDE_PORT)
          process.exit(Number(process.env.FAKE_OPEN_EXIT || 0))
        }, delay)
      } else {
        fs.writeFileSync(idePath, process.env.FAKE_IDE_PORT)
        process.exit(Number(process.env.FAKE_OPEN_EXIT || 0))
      }
    } else {
      process.exit(Number(process.env.FAKE_OPEN_EXIT || 0))
    }
  }
} else if (args[0] === 'auto') {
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
  fs.rmSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide'), { force: true })
  process.exit(0)
} else {
  process.exit(99)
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

function runStarter(extraEnv: NodeJS.ProcessEnv = {}, extraArgs: string[] = []) {
  const result = spawnSync(
    process.execPath,
    [
      starterPath,
      '--cli',
      fixture.cli,
      '--project',
      fixture.project,
      '--results',
      fixture.results,
      '--auto-port',
      String(fixture.autoPort),
      '--open-timeout-ms',
      '400',
      '--ide-timeout-ms',
      '600',
      '--auto-timeout-ms',
      '1200',
      '--poll-ms',
      '25',
      ...extraArgs,
    ],
    {
      cwd: repoRoot,
      env: { ...fixture.env, ...extraEnv },
      encoding: 'utf8',
      timeout: 10000,
    },
  )
  const debugLog = join(fixture.results, 'devtools-debug.log')
  if (result.status !== 0 && existsSync(debugLog)) {
    result.stderr += `\n${readFileSync(debugLog, 'utf8')}`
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
      '1200',
    ],
    {
      cwd: repoRoot,
      env: { ...fixture.env, ...extraEnv },
      encoding: 'utf8',
      timeout: 5000,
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
  const cliSource = join(root, 'fake-cli.cjs')
  const servicePath = join(root, 'fake-service.cjs')
  const servicePid = join(root, 'fake-service.pid')
  const serviceReady = join(root, 'fake-service.ready')
  const cli = process.platform === 'win32' ? join(root, 'fake-cli.cmd') : join(root, 'fake-cli')
  const log = join(root, 'fake-cli.log')
  const autoPort = await freePort()
  let actualAutoPort = await freePort()
  while (actualAutoPort === autoPort) actualAutoPort = await freePort()
  writeFileSync(cliSource, fakeCliSource)
  writeFileSync(servicePath, fakeServiceSource)
  if (process.platform === 'win32') {
    writeFileSync(cli, `@echo off\r\n"${process.execPath}" "${cliSource}" %*\r\n`)
  } else {
    writeFileSync(cli, `#!/bin/sh\nexec "${process.execPath}" "${cliSource}" "$@"\n`)
    chmodSync(cli, 0o755)
  }
  ideServer = createServer((socket) => socket.end())
  const idePort = await listen(ideServer)
  fixture = {
    root,
    project,
    results,
    profile,
    cli,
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
  it('opens the IDE, verifies its port, then starts automator with the exact project path', () => {
    const result = runStarter()

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
    const calls = readCalls()
    expect(calls.map(([command]) => command)).toEqual(['--lang', 'open', 'auto'])
    expect(calls[1]).toEqual(['open', '--project', fixture.project])
    expect(calls[2]).toEqual([
      'auto',
      '--project',
      fixture.project,
      '--auto-port',
      expect.any(String),
    ])
    expect(readFileSync(join(fixture.profile, '.ide-status'), 'utf8')).toBe('On')
    expect(existsSync(join(fixture.results, 'automator.pid'))).toBe(false)
  })

  it('fails without starting automator when cli open returns a nonzero exit code', () => {
    const result = runStarter({ FAKE_OPEN_EXIT: '7' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('退出码 7')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('bounds a hanging cli open call', () => {
    const startedAt = Date.now()
    const result = runStarter({ FAKE_OPEN_HANG: '1' })

    expect(result.status).toBe(1)
    expect(Date.now() - startedAt).toBeLessThan(5000)
    expect(result.stderr).toContain('超时')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('rejects a missing IDE port file', () => {
    const result = runStarter({ FAKE_WRITE_IDE: '0' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('.ide')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('rejects an IDE port file that is not connectable', () => {
    const result = runStarter({ FAKE_IDE_PORT: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('连接')
    expect(readCalls().some(([command]) => command === 'auto')).toBe(false)
  })

  it('waits for a transient empty IDE port file to finish writing', () => {
    const result = runStarter({ FAKE_IDE_WRITE_DELAY_MS: '150' })

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
  })

  it('accepts a successful short-lived cli auto command after the IDE port is ready', async () => {
    const result = runStarter()

    expect(result.status, result.stderr).toBe(0)
    expect(result.stdout).toContain('MINIAPP_AUTOMATOR_READY')
    expect(await canConnect(fixture.actualAutoPort)).toBe(true)
    expect(existsSync(fixture.servicePid)).toBe(true)
  })

  it('fails when cli auto returns a nonzero exit code', () => {
    const result = runStarter({ FAKE_AUTO_EXIT: '9' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('退出码 9')
    expect(existsSync(fixture.servicePid)).toBe(false)
  })

  it('bounds a hanging cli auto command', () => {
    const result = runStarter({ FAKE_AUTO_HANG: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).toContain('超时')
    expect(existsSync(fixture.servicePid)).toBe(false)
  })

  it('waits for the port when cli auto exits before the IDE starts listening', () => {
    const result = runStarter({ FAKE_AUTO_SKIP_SERVICE: '1' })

    expect(result.status).toBe(1)
    expect(result.stderr).not.toContain('提前退出')
    expect(result.stderr).toContain('未在')
  })

  it('verifies that cleanup stops the IDE service and removes its port file', async () => {
    const started = runStarter()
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
    const started = runStarter()
    expect(started.status, started.stderr).toBe(0)

    const cleaned = cleanup({ FAKE_QUIT_EXIT: '7' })

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('退出码 7')
    expect(existsSync(fixture.servicePid)).toBe(true)
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
    expect(await canConnect(fixture.actualAutoPort)).toBe(true)
  })

  it('verifies the actual automator port instead of only the requested port', async () => {
    const started = runStarter()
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
    const started = runStarter()
    expect(started.status, started.stderr).toBe(0)

    const cleaned = cleanup()

    expect(cleaned?.status).toBe(1)
    expect(cleaned?.stderr).toContain('清理未完成')
    expect(existsSync(join(fixture.results, 'ide-state.json'))).toBe(true)
    expect(await canConnect(fixture.actualAutoPort)).toBe(false)
    expect(await canConnect(Number(fixture.env.FAKE_IDE_PORT))).toBe(true)
  })

  it('does not treat a non-refused probe error as a closed port', async () => {
    const started = runStarter()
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
