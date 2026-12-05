import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { TestCase, TestResult, TestStep } from '@playwright/test/reporter';
import AssertionTelemetryReporter, {
  ASSERTION_TELEMETRY_NAME,
} from '../../e2e/assertion-telemetry-reporter';

const root = resolve(process.cwd(), '..');
const script = resolve(root, 'scripts', 'ci', 'check-e2e-shard-red-forensics.mjs');
const fixtures = resolve(root, 'scripts', 'ci', 'fixtures', 'e2e-shard-forensics');

function run(scenario: string) {
  return spawnSync(
    process.execPath,
    [script, '--mode', 'zero-assertion', '--artifacts', resolve(fixtures, scenario)],
    {
      cwd: root,
      encoding: 'utf8',
    }
  );
}

describe('零断言门禁', () => {
  it('接受带运行时断言计数的报告', () => {
    const result = run('assert-ok-run');
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('共核 1 个执行用例、1 个通过 result');
  });

  it('拒绝运行时零断言用例', () => {
    const result = run('zero-assert-run');
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('运行时断言计数为 0');
  });

  it('拒绝缺失断言遥测的报告', () => {
    const result = run('missing-telemetry-run');
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('断言遥测附件数=0');
  });

  it('部分分片缺报告时不默认通过', () => {
    const result = run('partial-missing-run');
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('缺 Playwright JSON 报告，零断言无法核验');
    expect(result.stdout).toContain('E2E-ZERO-ASSERT-COUNT 1');
  });

  it('拒绝多份报告计数相互抵消', () => {
    const result = run('count-cancel-run');
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('stats 执行数=0 与报告树执行用例数=1 不一致');
    expect(result.stderr).toContain('stats 跳过数=0 与报告树跳过用例数=1 不一致');
  });

  it('缺 JSON 报告时不默认通过', () => {
    const result = run('empty-shard-run');
    expect(result.status).toBe(2);
    expect(result.stdout).toContain('E2E-FORENSICS-SKIP');
  });
});

describe('断言遥测 Reporter', () => {
  it('累计 expect 步骤并写入唯一附件', () => {
    const reporter = new AssertionTelemetryReporter();
    const test = { expectedStatus: 'passed' } as TestCase;
    const result = {
      status: 'passed',
      workerIndex: 2,
      retry: 1,
      attachments: [{ name: ASSERTION_TELEMETRY_NAME, contentType: 'text/plain' }],
    } as TestResult;

    reporter.onStepEnd(test, result, { category: 'expect' } as TestStep);
    reporter.onStepEnd(test, result, { category: 'expect' } as TestStep);
    reporter.onStepEnd(test, result, { category: 'test.step' } as TestStep);
    reporter.onTestEnd(test, result);

    expect(result.attachments).toHaveLength(1);
    const payload = JSON.parse(result.attachments[0]!.body!.toString('utf8'));
    expect(payload).toEqual({
      schema: 1,
      assertionCount: 2,
      expectedStatus: 'passed',
      resultStatus: 'passed',
      workerIndex: 2,
      retry: 1,
    });
  });
});
