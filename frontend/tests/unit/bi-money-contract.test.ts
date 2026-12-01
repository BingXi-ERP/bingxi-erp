import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import * as money from '@/utils/money';

// Static source evidence, not PostgreSQL/HTTP execution. Runtime decimal formatting uses real code.
const read = (file: string) =>
  readFileSync(fileURLToPath(new URL(`../../../${file}`, import.meta.url)), 'utf8').replace(
    /\r\n/g,
    '\n'
  );
const types = read('backend/src/services/bi_analysis_ops/types.rs');
const drill = read('backend/src/services/bi_analysis_ops/drilldown.rs');
const olap = read('backend/src/services/bi_analysis_ops/olap.rs');
const sales = read('backend/src/services/sales_analysis_service.rs');
const api = read('frontend/src/api/bi.ts');
const view = read('frontend/src/views/bi/SalesAnalysis.vue');

function block(source: string, kind: string, name: string) {
  const match = source.match(new RegExp(`${kind} ${name} \\{([\\s\\S]*?)\\n\\}`));
  if (match === null) throw new Error(`Missing ${kind} ${name}`);
  return match[1];
}
const fields = {
  TimeSeriesPoint: ['total_amount', 'profit_amount'],
  CustomerRank: ['total_amount'],
  ProductRank: ['total_amount'],
  RegionStat: ['total_amount'],
  CategoryStat: ['total_amount'],
  ProfitAnalysis: ['total_revenue', 'avg_order_value'],
  KpiSummary: ['total_sales', 'avg_order_value'],
};

describe('BI Decimal money contract', () => {
  it('locks public Rust/TS monetary fields to decimal strings', () => {
    for (const [name, keys] of Object.entries(fields)) {
      for (const key of keys) {
        expect(block(types, 'struct', name)).toMatch(new RegExp(`pub ${key}: String,`));
        expect(block(api, 'interface', name)).toMatch(new RegExp(`${key}: BiMoney;`));
      }
    }
    for (const key of ['total_cost', 'total_profit']) {
      expect(block(types, 'struct', 'ProfitAnalysis')).toContain(`pub ${key}: Option<String>`);
      expect(block(api, 'interface', 'ProfitAnalysis')).toContain(`${key}?: BiMoney`);
    }
  });

  it('keeps order-drilldown amounts on the Decimal string path', () => {
    expect(drill.match(/"amount": dec_to_money_string\(r.amount\)/g)).toHaveLength(2);
    for (const name of ['DrilldownCustomerOrderItem', 'DrilldownProductOrderItem'])
      expect(block(api, 'interface', name)).toContain('amount: BiMoney;');
    expect(drill).not.toMatch(/dec_to_f64\(r\.(?:amount|total_amount|profit_amount)\)/);
  });

  it('serializes monetary pivot cells as text, keeping non-money measures numeric', () => {
    expect(olap).toContain('matches!(measure, "total_amount" | "profit_amount")');
    expect(olap).toContain('dec_to_money_string(r.measure_value)');
    expect(olap).toContain('dec_to_f64(r.measure_value)');
    expect(olap).not.toContain('HashMap<String, f64>');
  });

  it('adapts every reused sales-analysis money leg without float reconstruction', () => {
    expect(sales).not.toContain('crate::utils::decimal::from_f64');
    expect(sales).not.toContain('HashMap<&str, f64>');
    expect(sales).toContain('parse::<Decimal>()');
    expect(sales).not.toContain('format_trend_decimal(p.total_amount)');
    expect(sales).not.toContain('format_trend_decimal(p.profit_amount)');
  });

  it('formats large, negative and scaled decimal text without Number conversion', () => {
    expect(money.formatDecimalText).toBeTypeOf('function');
    expect(money.formatDecimalText('9007199254740993.2500')).toBe('9,007,199,254,740,993.25');
    expect(money.formatDecimalText('-0.0200')).toBe('-0.02');
    expect(money.formatDecimalText('0.30')).toBe('0.3');
    expect(money.formatDecimalText('123456.000')).toBe('123,456');
    for (const invalid of ['1e3', 'NaN', '', ' 1.00 ', 123.45])
      expect(() => money.formatDecimalText(invalid as string)).toThrow();
  });

  it('does not convert Web BI source money to numbers, even for chart data', () => {
    expect(view).not.toContain('plotValue(');
    expect(view).not.toMatch(/formatCurrency\([^)]*(?:number|Number\()/);
    expect(view).toContain('formatDecimalText');
    expect(view).toContain('valueFormatter:');
  });

  it('fails visibly when a source declaration disappears', () => {
    expect(() => block('', 'struct', 'TimeSeriesPoint')).toThrow();
    const mutated = types.replace('pub total_amount: String,', 'pub total_amount: f64,');
    expect(mutated).not.toBe(types);
    expect(block(mutated, 'struct', 'TimeSeriesPoint')).not.toContain('pub total_amount: String,');
  });
});
