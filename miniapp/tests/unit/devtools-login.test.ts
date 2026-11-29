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
const args = process.argv.slice(2)
if (args[0] === '--lang' && args.includes('--debug')) {
  console.log('[info] userDirPath ' + process.env.FAKE_PROFILE_DIR)
  process.exit(0)
}
if (args[0] === 'login') {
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

let root = ''
let results = ''
let cli = ''
let approveFile = ''
let profileDir = ''

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'bingxi-devtools-login-'))
  results = join(root, 'results')
  approveFile = join(root, 'approve')
  profileDir = join(root, 'profile', 'Default')
  mkdirSync(results, { recursive: true })
  const source = join(root, 'fake-cli.js')
  writeFileSync(source, fakeCliSource)
  cli = process.platform === 'win32' ? join(root, 'fake-cli.cmd') : join(root, 'fake-cli')
  if (process.platform === 'win32') {
    writeFileSync(cli, `@echo off\r\n"${process.execPath}" "${source}" %*\r\n`)
  } else {
    writeFileSync(cli, `#!/bin/sh\nexec "${process.execPath}" "${source}" "$@"\n`)
    chmodSync(cli, 0o755)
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
  })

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
