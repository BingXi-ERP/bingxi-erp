/**
 * 纺织面料全幅重量换算（测试方口径：按行业标准全幅换算）。
 *
 * - 重量kg = 米数 × 克重g/m² × 幅宽m ÷ 1000
 * - 每公斤米数 = 1000 ÷ (克重 × 幅宽m)
 * - 每米价 = 每公斤价 × 克重 × 幅宽m ÷ 1000
 *
 * 全程在 BigInt 定点（1e6）与十进制字符串域计算，不经 Number 中转丢精度；
 * 非法输入、非正值与非十进制文本 fail-closed 抛错，不静默返回 0。
 */

const SCALE = 1_000_000n;
const DECIMAL_RE = /^-?\d+(?:\.\d+)?$/;

function toFixed(value: string | number): bigint {
  const text = typeof value === 'number' ? String(value) : value;
  if (!DECIMAL_RE.test(text)) {
    throw new Error(`weight 换算收到非十进制文本: ${text}`);
  }
  const negative = text.startsWith('-');
  const [whole = '0', fraction = ''] = text.replace(/^-/, '').split('.');
  const scaled = BigInt(whole) * SCALE + BigInt((fraction + '000000').slice(0, 6));
  return negative ? -scaled : scaled;
}

function fromFixed(value: bigint, dp = 2): string {
  const factor = 10n ** BigInt(6 - dp);
  const rounded = (value + factor / 2n) / factor;
  const sign = rounded < 0n ? '-' : '';
  const abs = rounded < 0n ? -rounded : rounded;
  const whole = abs / 10n ** BigInt(dp);
  const fraction = (abs % 10n ** BigInt(dp)).toString().padStart(dp, '0');
  return dp === 0 ? `${sign}${whole}` : `${sign}${whole}.${fraction}`;
}

function requirePositive(value: string | number, label: string): bigint {
  const fixed = toFixed(value);
  if (fixed <= 0n) {
    throw new Error(`${label}必须大于 0`);
  }
  return fixed;
}

/** 产品主档幅宽单位为 cm，换算为米（全幅换算公式入参用米） */
export function widthCmToMeters(widthCm: string | number): string {
  return fromFixed(requirePositive(widthCm, '幅宽') / 100n, 4);
}

/** 重量kg = 米数 × 克重g/m² × 幅宽m ÷ 1000 */
export function calcTheoreticalWeightKg(
  meters: string | number,
  gramWeight: string | number,
  widthMeters: string | number
): string {
  const m = requirePositive(meters, '米数');
  const g = requirePositive(gramWeight, '克重');
  const w = requirePositive(widthMeters, '幅宽');
  return fromFixed((m * g * w) / (1000n * SCALE * SCALE), 2);
}

/** 每公斤米数 = 1000 ÷ (克重 × 幅宽m) */
export function calcMetersPerKg(gramWeight: string | number, widthMeters: string | number): string {
  const g = requirePositive(gramWeight, '克重');
  const w = requirePositive(widthMeters, '幅宽');
  const denominator = (g * w) / SCALE;
  if (denominator <= 0n) {
    throw new Error('克重与幅宽乘积过小，无法换算每公斤米数');
  }
  return fromFixed((1000n * SCALE * SCALE) / denominator, 4);
}

/** 每米价 = 每公斤价 × 克重 × 幅宽m ÷ 1000 */
export function calcPricePerMeter(
  pricePerKg: string | number,
  gramWeight: string | number,
  widthMeters: string | number
): string {
  const p = requirePositive(pricePerKg, '每公斤价');
  const g = requirePositive(gramWeight, '克重');
  const w = requirePositive(widthMeters, '幅宽');
  return fromFixed((p * g * w) / (1000n * SCALE * SCALE), 2);
}
