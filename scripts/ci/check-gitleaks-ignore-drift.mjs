import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const EXPECTED = Object.freeze({
  fingerprint: null,
  file: '.github/workflows/miniapp-e2e.yml',
});

function git(cwd, args) {
  const result = spawnSync('git', ['-C', cwd, ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (result.error) throw result.error;
  return result;
}

export function validateIgnore({ cwd = process.cwd(), expected = EXPECTED } = {}) {
  const entries = fs
    .readFileSync(path.join(cwd, '.gitleaksignore'), 'utf8')
    .split(/\r?\n/)
    .map(line => line.trim())
    .filter(line => line && !line.startsWith('#'));
  if (expected.fingerprint === null) {
    if (entries.length !== 0) {
      throw new Error('当前分支不允许历史泄露忽略指纹');
    }
    const atHead = git(cwd, ['ls-tree', '-r', '--name-only', 'HEAD', '--', expected.file]);
    if (atHead.status !== 0) throw new Error('无法读取当前 HEAD 文件树');
    const fileAtHead = atHead.stdout.trim();
    if (fileAtHead) throw new Error('历史泄露文件仍存在于当前 HEAD，禁止继续忽略');
    return {
      valid: true,
      leak_commit: null,
      file: expected.file,
      fingerprint: null,
      ancestry: 'not-applicable',
      file_at_head: null,
      historical_line: null,
    };
  }
  if (entries.length !== 1 || entries[0] !== expected.fingerprint) {
    throw new Error('gitleaks 忽略清单必须唯一包含已批准的精确历史指纹');
  }

  const leak = git(cwd, ['cat-file', '-e', `${expected.leakCommit}^{commit}`]);
  if (leak.status !== 0) throw new Error('历史泄露提交不存在，忽略指纹不可验证');

  const ancestry = git(cwd, ['merge-base', '--is-ancestor', expected.leakCommit, 'HEAD']);
  if (ancestry.status === 0) throw new Error('历史泄露提交已进入当前 HEAD 祖先链，必须重新裁定');
  if (ancestry.status !== 1) throw new Error('无法判定历史泄露提交与 HEAD 的祖先关系');

  const atHead = git(cwd, ['ls-tree', '-r', '--name-only', 'HEAD', '--', expected.file]);
  if (atHead.status !== 0) throw new Error('无法读取当前 HEAD 文件树');
  const fileAtHead = atHead.stdout.trim();
  if (fileAtHead) throw new Error('历史泄露文件仍存在于当前 HEAD，禁止继续忽略');

  const historical = git(cwd, ['show', `${expected.leakCommit}:${expected.file}`]);
  if (historical.status !== 0) throw new Error('历史泄露提交中不存在目标文件，忽略指纹不可验证');
  const historicalLines = historical.stdout.split(/\r?\n/);
  const historicalLine = historicalLines[expected.line - 1];
  const initTokenLines = historicalLines.filter(line => line.includes('INIT_TOKEN'));
  if (
    !Number.isInteger(expected.line) ||
    expected.line < 1 ||
    !historicalLine?.includes('INIT_TOKEN') ||
    initTokenLines.length !== 1
  ) {
    throw new Error('历史泄露指纹定位漂移：目标行必须是唯一的 INIT_TOKEN 行');
  }

  return {
    valid: true,
    leak_commit: expected.leakCommit,
    file: expected.file,
    fingerprint: expected.fingerprint,
    ancestry: 'outside_pr',
    file_at_head: null,
    historical_line: expected.line,
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  try {
    console.log(JSON.stringify(validateIgnore(), null, 2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
