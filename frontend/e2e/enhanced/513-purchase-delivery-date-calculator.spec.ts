// 采购交期计算：下单人当场手填交货周期，后端只做「起始日 + 手填天数 → 跳过周末」的纯日期算术。
// 2026-12-15 业务裁定：不再查供应商历史均值、不再按物料复杂度估算（后者非真实测算）。
// 后端判据：handlers/purchase_order_handler.rs 定义 CalculateDeliveryRequest{order_date, lead_time_days}
// 与出参；services/purchase_delivery_calculator.rs::calculate_delivery_date 组装结果：
// avg_lead_time_days=手填天数、max_production_days=0、historical_orders=0、
// calculation_basis=「用户当场手填交货周期 N 天」；add_business_days 从起始日次日起跳过周末。
import type { Page } from '@playwright/test';
import { expect, test } from '../diagnose-fixture';
import { apiCallExpectFail, apiCallRaw, failureCode, loginViaUI } from '../flow/helpers';

interface DeliveryResult {
  suggested_date?: string;
  avg_lead_time_days?: number;
  max_production_days?: number;
  calculation_basis?: string;
  historical_orders?: number;
}

const ORDER_DATE = '2026-01-05';

function int(value: unknown, label: string): number {
  expect(Number.isInteger(value), `[513] ${label} 须整数，实际=${JSON.stringify(value)}`).toBe(
    true
  );
  return value as number;
}

/** 按手填交货周期核算建议交货日，断言出参形状与字段语义（纯手填契约）。 */
async function calculate(page: Page, leadTimeDays: number): Promise<DeliveryResult> {
  const result = await apiCallRaw<DeliveryResult>(page, 'POST', '/purchase/orders/delivery-date', {
    order_date: ORDER_DATE,
    lead_time_days: leadTimeDays,
  });
  expect(
    typeof result?.suggested_date === 'string',
    `[513] suggested_date 须 YYYY-MM-DD，实际=${JSON.stringify(result)}`
  ).toBe(true);
  expect(result.calculation_basis, '[513] 计算依据须如实写明来源为用户手填').toBe(
    `用户当场手填交货周期 ${leadTimeDays} 天`
  );
  expect(
    int(result.historical_orders, 'historical_orders'),
    '[513] 手填模式不查历史，样本数恒 0'
  ).toBe(0);
  expect(
    int(result.avg_lead_time_days, 'avg_lead_time_days'),
    '[513] avg_lead_time_days 回显用户手填天数'
  ).toBe(leadTimeDays);
  expect(
    int(result.max_production_days, 'max_production_days'),
    '[513] 手填模式无生产周期分项，恒 0'
  ).toBe(0);
  console.warn(
    `[513] 手填交期 lead_time_days=${leadTimeDays} suggested=${result.suggested_date} basis=${result.calculation_basis}`
  );
  return result;
}

test.describe('513 采购交期计算（用户手填）', () => {
  test('513-01 手填 7 天跳过周末推进到 2026-01-14', async ({ page }) => {
    await loginViaUI(page);
    // 2026-01-05 是周一；次日起推进 7 个工作日 → 2026-01-14（周三），跳过 10/11 周末。
    const result = await calculate(page, 7);
    expect(result.suggested_date, '[513] 7 个工作日推进到 2026-01-14').toBe('2026-01-14');
  });

  test('513-02 手填不同周期均按同一起始日独立核算', async ({ page }) => {
    await loginViaUI(page);
    // 手填 3 个工作日：周二(6)、周三(7)、周四(8) → 2026-01-08。
    const short = await calculate(page, 3);
    expect(short.suggested_date, '[513] 3 个工作日推进到 2026-01-08').toBe('2026-01-08');
    // 手填 10 个工作日 → 2026-01-19。
    const longer = await calculate(page, 10);
    expect(longer.suggested_date, '[513] 10 个工作日推进到 2026-01-19').toBe('2026-01-19');
  });

  test('513-03 非正数交货周期被显式拒绝，不静默兜底', async ({ page }) => {
    await loginViaUI(page);
    // 用户口径错误（0 天）必须被后端拒绝为校验错误，而非返回默认值。
    const fail = await apiCallExpectFail(page, 'POST', '/purchase/orders/delivery-date', {
      order_date: ORDER_DATE,
      lead_time_days: 0,
    });
    expect(fail.status, `[513] 0 天交期应被拒绝为 4xx，实际 ${fail.status}`).toBeGreaterThanOrEqual(
      400
    );
    expect(fail.status, `[513] 0 天交期应被拒绝为 4xx，实际 ${fail.status}`).toBeLessThan(500);
    expect(
      failureCode(fail),
      `[513] 拒绝须归因到校验类机器码，实际：${JSON.stringify(fail).slice(0, 200)}`
    ).toBe('VALIDATION_ERROR');
  });
});
