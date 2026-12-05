import type { Reporter, TestCase, TestResult, TestStep } from '@playwright/test/reporter';

export const ASSERTION_TELEMETRY_NAME = 'e2e-assertion-telemetry';

export default class AssertionTelemetryReporter implements Reporter {
  private readonly counts = new WeakMap<TestResult, number>();

  onStepEnd(_test: TestCase, result: TestResult, step: TestStep): void {
    if (step.category !== 'expect') return;
    this.counts.set(result, (this.counts.get(result) ?? 0) + 1);
  }

  onTestEnd(test: TestCase, result: TestResult): void {
    const assertionCount = this.counts.get(result) ?? 0;
    const payload = {
      schema: 1,
      assertionCount,
      expectedStatus: test.expectedStatus,
      resultStatus: result.status,
      workerIndex: result.workerIndex,
      retry: result.retry,
    };
    result.attachments = result.attachments.filter(
      attachment => attachment.name !== ASSERTION_TELEMETRY_NAME
    );
    result.attachments.push({
      name: ASSERTION_TELEMETRY_NAME,
      contentType: 'application/json',
      body: Buffer.from(JSON.stringify(payload)),
    });
  }
}
