import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';

import { validateIgnore } from './check-gitleaks-ignore-drift.mjs';

const FILE = '.github/workflows/miniapp-e2e.yml';

function git(cwd, args) {
  const result = spawnSync('git', ['-C', cwd, ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  assert.equal(result.status, 0, `git ${args.join(' ')} 失败：${result.stderr || result.stdout}`);
  return result.stdout.trim();
}

function commit(cwd, message) {
  git(cwd, ['add', '-A']);
  git(cwd, ['commit', '--quiet', '--allow-empty', '-m', message]);
  return git(cwd, ['rev-parse', 'HEAD']);
}

function makeRepo(t, mode = 'valid') {
  const cwd = mkdtempSync(path.join(tmpdir(), 'gitleaks-ignore-drift-'));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));

  git(cwd, ['init', '--quiet']);
  git(cwd, ['config', 'user.email', 'gitleaks-guard@example.com']);
  git(cwd, ['config', 'user.name', 'gitleaks guard test']);
  git(cwd, ['config', 'commit.gpgsign', 'false']);
  mkdirSync(path.dirname(path.join(cwd, FILE)), { recursive: true });
  writeFileSync(
    path.join(cwd, FILE),
    `${Array.from({ length: 45 }, (_, index) => `# line ${index + 1}`).join('\n')}\nINIT_TOKEN: "redacted-test-value"\n`
  );
  const leakCommit = commit(cwd, 'historical leak fixture');

  if (mode === 'ancestor') {
    writeFileSync(path.join(cwd, 'keep-history.txt'), 'head descends from leak\n');
    commit(cwd, 'head descends from historical leak');
  } else {
    git(cwd, ['checkout', '--quiet', '--orphan', 'current-without-leak-ancestor']);
    git(cwd, ['rm', '-rf', '.']);
    if (mode === 'file-present') {
      mkdirSync(path.dirname(path.join(cwd, FILE)), { recursive: true });
      writeFileSync(path.join(cwd, FILE), 'INIT_TOKEN: "redacted-test-value"\n');
      commit(cwd, 'file present on independent head');
    } else if (mode === 'valid') {
      commit(cwd, 'independent head without leaked file');
    } else {
      throw new Error(`未知测试形态：${mode}`);
    }
  }

  const expected = {
    leakCommit,
    file: FILE,
    line: 46,
    fingerprint: `${leakCommit}:${FILE}:generic-api-key:46`,
  };
  writeFileSync(path.join(cwd, '.gitleaksignore'), `${expected.fingerprint}\n`);
  return { cwd, expected };
}

test('零忽略模式只接受空清单且 HEAD 无泄露文件', t => {
  const { cwd } = makeRepo(t);
  const expected = { fingerprint: null, file: FILE };
  writeFileSync(path.join(cwd, '.gitleaksignore'), '# no approved ignores\n');
  const result = validateIgnore({ cwd, expected });
  assert.equal(result.valid, true);
  assert.equal(result.fingerprint, null);
  assert.equal(result.ancestry, 'not-applicable');

  writeFileSync(path.join(cwd, '.gitleaksignore'), `${'0'.repeat(40)}:other.yml:generic-api-key:1\n`);
  assert.throws(() => validateIgnore({ cwd, expected }), /不允许历史泄露忽略指纹/);
});

test('零忽略模式在 HEAD 重新出现泄露文件时拒绝', t => {
  const { cwd } = makeRepo(t, 'file-present');
  writeFileSync(path.join(cwd, '.gitleaksignore'), '');
  assert.throws(
    () => validateIgnore({ cwd, expected: { fingerprint: null, file: FILE } }),
    /仍存在于当前 HEAD/
  );
});

test('精确历史指纹、非祖先且 HEAD 无文件时接受', t => {
  const { cwd, expected } = makeRepo(t);
  const result = validateIgnore({ cwd, expected });
  assert.equal(result.valid, true);
  assert.equal(result.ancestry, 'outside_pr');
  assert.equal(result.file_at_head, null);
  assert.equal(result.historical_line, 46);
});

test('忽略清单增加第二条指纹时拒绝', t => {
  const { cwd, expected } = makeRepo(t);
  writeFileSync(
    path.join(cwd, '.gitleaksignore'),
    `${expected.fingerprint}\n${'0'.repeat(40)}:other.yml:generic-api-key:1\n`
  );
  assert.throws(() => validateIgnore({ cwd, expected }), /必须唯一包含已批准的精确历史指纹/);
});

test('历史提交进入 HEAD 祖先链时拒绝', t => {
  const { cwd, expected } = makeRepo(t, 'ancestor');
  assert.throws(() => validateIgnore({ cwd, expected }), /已进入当前 HEAD 祖先链/);
});

test('HEAD 重新出现泄露文件时拒绝', t => {
  const { cwd, expected } = makeRepo(t, 'file-present');
  assert.throws(() => validateIgnore({ cwd, expected }), /仍存在于当前 HEAD/);
});

test('历史指纹行号或内容漂移时拒绝', t => {
  const { cwd, expected } = makeRepo(t);
  assert.throws(
    () => validateIgnore({ cwd, expected: { ...expected, line: 45 } }),
    /历史泄露指纹定位漂移/
  );
  assert.throws(
    () =>
      validateIgnore({
        cwd,
        expected: { ...expected, fingerprint: `${expected.leakCommit}:${FILE}:generic-api-key:45` },
      }),
    /必须唯一包含已批准的精确历史指纹/
  );
});
