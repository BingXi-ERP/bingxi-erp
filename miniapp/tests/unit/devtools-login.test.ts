import { spawnSync } from 'node:child_process'
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

const repoRoot = resolve(import.meta.dirname, '../../..')
const scriptPath = join(repoRoot, 'scripts/ci/start-miniapp-devtools-login.mjs')
const tinyPng =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Wl2nWQAAAAASUVORK5CYII='
const fakeCliSource = `#!/usr/bin/env node
const fs = require('node:fs')
const path = require('node:path')
const args = process.argv.slice(2)
if (args[0] === '--lang' && args.includes('--debug')) {
  console.log('[info] userDirPath ' + process.env.FAKE_PROFILE_DIR)
  console.log('[info] installPath ' + process.env.FAKE_INSTALL_PATH)
  console.log('[info] appPath ' + (process.platform === 'win32' ? 'fake-ide.cmd' : 'fake-ide'))
  process.exit(0)
}
if (args[0] === 'login') {
  if (!fs.existsSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide'))) {
    console.log('[error] login failed Error: wait IDE port timeout')
    process.exit(1)
  }
  console.log('- waiting for scan and login')
  console.log('data:image/png;base64,${tinyPng}')
  if (process.env.FAKE_LOGIN_FAIL === '1') {
    console.log('[error] login failed Error: 二维码超时，请重试 (code 25)')
    process.exit(0)
  }
  const deadline = Date.now() + 5000
  const timer = setInterval(() => {
    if (fs.existsSync(process.env.FAKE_LOGIN_APPROVE)) {
      clearInterval(timer)
      console.log('✔ login')
      process.exit(0)
    }
    if (Date.now() >= deadline) process.exit(0)
  }, 10)
} else if (args[0] === 'islogin') {
  console.log(JSON.stringify({ login: process.env.FAKE_IS_LOGIN !== 'false' }))
  process.exit(0)
} else {
  process.exit(99)
}
`

const fakeIdeSource = `#!/usr/bin/env node
const fs = require('node:fs')
const net = require('node:net')
const path = require('node:path')
const countFile = process.env.FAKE_IDE_LAUNCH_COUNT
const count = fs.existsSync(countFile) ? Number(fs.readFileSync(countFile, 'utf8')) + 1 : 1
fs.writeFileSync(countFile, String(count))
if (process.env.FAKE_IDE_MIGRATE === '1' && count === 1) {
  fs.writeFileSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide-status'), 'Off')
  setInterval(() => {}, 1000)
} else {
  const server = net.createServer()
  server.listen(0, '127.0.0.1', () => {
    fs.writeFileSync(path.join(process.env.FAKE_PROFILE_DIR, '.ide'), String(server.address().port))
  })
  setInterval(() => {}, 1000)
}
`

let root = ''
let results = ''
let cli = ''
let approveFile = ''
let profileDir = ''
let installPath = ''
let ideLaunchCount = ''

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'bingxi-devtools-login-'))
  results = join(root, 'results')
  approveFile = join(root, 'approve')
  profileDir = join(root, '0123456789abcdef0123456789abcdef', 'Default')
  installPath = join(root, 'install')
  ideLaunchCount = join(root, 'ide-launch-count')
  mkdirSync(results, { recursive: true })
  mkdirSync(installPath, { recursive: true })
  const source = join(root, 'fake-cli.js')
  const ideSource = join(root, 'fake-ide.js')
  writeFileSync(source, fakeCliSource)
  writeFileSync(ideSource, fakeIdeSource)
  cli = process.platform === 'win32' ? join(root, 'fake-cli.cmd') : join(root, 'fake-cli')
  const ide = join(installPath, process.platform === 'win32' ? 'fake-ide.cmd' : 'fake-ide')
  if (process.platform === 'win32') {
    writeFileSync(cli, `@echo off\r\n"${process.execPath}" "${source}" %*\r\n`)
    writeFileSync(ide, `@echo off\r\n"${process.execPath}" "${ideSource}" %*\r\n`)
  } else {
    writeFileSync(cli, `#!/bin/sh\nexec "${process.execPath}" "${source}" "$@"\n`)
    writeFileSync(ide, `#!/bin/sh\nexec "${process.execPath}" "${ideSource}" "$@"\n`)
    chmodSync(cli, 0o755)
    chmodSync(ide, 0o755)
  }
})

afterEach(() => {
  const statePath = join(results, 'devtools-login-state.json')
  if (existsSync(statePath)) {
    runScript('cleanup')
  }
  rmSync(root, { recursive: true, force: true })
})

function runScript(mode: 'start' | 'wait' | 'cleanup', extraEnv: Record<string, string> = {}) {
  return spawnSync(
    process.execPath,
    [scriptPath, mode, '--cli', cli, '--results', results, '--timeout-ms', '5000'],
    {
      encoding: 'utf8',
      env: {
        ...process.env,
        FAKE_LOGIN_APPROVE: approveFile,
        FAKE_PROFILE_DIR: profileDir,
        FAKE_INSTALL_PATH: installPath,
        FAKE_IDE_LAUNCH_COUNT: ideLaunchCount,
        FAKE_IDE_MIGRATE: '0',
        FAKE_LOGIN_FAIL: '0',
        FAKE_IS_LOGIN: 'true',
        ...extraEnv,
      },
      timeout: 10_000,
    },
  )
}

describe('devtools interactive login', () => {
  it('starts a one-time QR login, redacts the raw QR log, and waits for real login', () => {
    const started = runScript('start')
    expect(started.status, started.stderr).toBe(0)
    expect(started.stdout).toContain('MINIAPP_DEVTOOLS_LOGIN_QR_READY')
    expect(readFileSync(join(profileDir, '.ide-status'), 'utf8')).toBe('On')
    expect(existsSync(join(profileDir, '.ide'))).toBe(true)
    expect(existsSync(join(results, 'ide.pid'))).toBe(true)

    const qrPath = join(results, 'devtools-login-qr.png')
    expect(existsSync(qrPath)).toBe(true)
    expect(readFileSync(qrPath).toString('base64')).toBe(tinyPng)
    expect(existsSync(join(results, 'devtools-login-state.json'))).toBe(true)
    expect(readFileSync(join(results, 'devtools-login.log'), 'utf8')).not.toContain(tinyPng)

    writeFileSync(approveFile, 'approved')
    const waited = runScript('wait')
    expect(waited.status, waited.stderr).toBe(0)
    expect(waited.stdout).toContain('MINIAPP_DEVTOOLS_LOGIN_OK')
    expect(existsSync(join(results, 'devtools-login-state.json'))).toBe(false)
    expect(existsSync(join(results, '.devtools-login-raw.log'))).toBe(false)
    expect(existsSync(join(profileDir, '.ide'))).toBe(false)
    expect(existsSync(join(results, 'ide.pid'))).toBe(false)
  })

  it('restarts the IDE after first-run migration disables the service port', () => {
    const started = runScript('start', { FAKE_IDE_MIGRATE: '1' })
    expect(started.status, started.stderr).toBe(0)
    expect(started.stdout).toContain('MINIAPP_DEVTOOLS_LOGIN_QR_READY')
    expect(readFileSync(ideLaunchCount, 'utf8')).toBe('2')
    expect(readFileSync(join(profileDir, '.ide-status'), 'utf8')).toBe('On')
    expect(existsSync(join(profileDir, '.ide'))).toBe(true)
  }, 15_000)

  it('rejects a zero-exit CLI login failure instead of treating it as success', () => {
    const started = runScript('start', { FAKE_LOGIN_FAIL: '1' })
    expect(started.status, started.stderr).toBe(0)

    const waited = runScript('wait')
    expect(waited.status).not.toBe(0)
    expect(waited.stderr).toContain('二维码超时')
  })

  it('rejects a CLI islogin response that is not authenticated', () => {
    const started = runScript('start')
    expect(started.status, started.stderr).toBe(0)
    writeFileSync(approveFile, 'approved')

    const waited = runScript('wait', { FAKE_IS_LOGIN: 'false' })
    expect(waited.status).not.toBe(0)
    expect(waited.stderr).toContain('未登录')
  })
})
