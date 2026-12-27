import { describe, expect, it } from 'vitest';
import {
  calcMetersPerKg,
  calcPricePerMeter,
  calcTheoreticalWeightKg,
  widthCmToMeters,
} from '@/utils/weight';

describe('全幅重量换算（测试方标准公式）', () => {
  it('幅宽 cm 转 m', () => {
    expect(widthCmToMeters(150)).toBe('1.5000');
    expect(widthCmToMeters('160.5')).toBe('1.6050');
  });

  it('重量kg = 米数 × 克重 × 幅宽m ÷ 1000', () => {
    expect(calcTheoreticalWeightKg(100, 200, 1.5)).toBe('30.00');
    expect(calcTheoreticalWeightKg('40.5', '180', '1.6')).toBe('11.66');
  });

  it('每公斤米数 = 1000 ÷ (克重 × 幅宽m)', () => {
    expect(calcMetersPerKg(200, 1.5)).toBe('3.3333');
    expect(calcMetersPerKg(250, 2)).toBe('2.0000');
  });

  it('每米价 = 每公斤价 × 克重 × 幅宽m ÷ 1000', () => {
    expect(calcPricePerMeter(20, 200, 1.5)).toBe('6.00');
    expect(calcPricePerMeter('35.5', '180', '1.6')).toBe('10.22');
  });

  it('非法输入与非正值 fail-closed', () => {
    expect(() => calcTheoreticalWeightKg(0, 200, 1.5)).toThrow('米数必须大于 0');
    expect(() => calcMetersPerKg(200, 0)).toThrow('幅宽必须大于 0');
    expect(() => calcPricePerMeter('abc', 200, 1.5)).toThrow('非十进制文本');
  });
});
