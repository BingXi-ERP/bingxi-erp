import { describe, expect, it } from 'vitest';
import { numberInputRules, validateNumberInput } from '@/utils/number-input';

const options = { label: '数值', min: 0, precision: 2 } as const;

describe('validateNumberInput 十进制词法与空值', () => {
  it.each(['1e-3', '0x10', '0b10', '0o10', 'Infinity', 'NaN', '1,000', '1 000'])(
    '拒绝非十进制普通数字文本 %s',
    value => {
      expect(validateNumberInput(value, options)).toBe('数值必须是数字');
    }
  );

  it.each(['0', '15.50', '.5', '1.'])('接受普通十进制文本 %s', value => {
    expect(validateNumberInput(value, options)).toBeNull();
  });

  it('按词法小数位拒绝指数记数法绕过精度', () => {
    expect(validateNumberInput('1e-3', options)).toBe('数值必须是数字');
  });

  it('可选字段纯空白按空值处理', () => {
    expect(validateNumberInput('   ', options)).toBeNull();
  });

  it('必填字段纯空白按空值处理', () => {
    expect(validateNumberInput('   ', { ...options, required: true })).toBe('数值不能为空');
  });

  it('保留数字零与空值的区别', () => {
    expect(validateNumberInput(0, options)).toBeNull();
    expect(validateNumberInput('', options)).toBeNull();
  });
});

describe('numberInputRules 必填语义', () => {
  const validateWithRules = (value: string, required: boolean) => {
    const rule = numberInputRules({ label: '计提年度', required, min: 2000, integer: true }).at(
      -1
    )!;
    return new Promise<string | undefined>(resolve => {
      rule.validator!({} as never, value, error => resolve(error?.message));
    });
  };

  it.each(['', '   '])('必填空白 %j 在生成规则中仍被拦截', async value => {
    expect(await validateWithRules(value, true)).toBe('计提年度不能为空');
  });

  it.each(['', '   '])('可选空白 %j 在生成规则中通过', async value => {
    expect(await validateWithRules(value, false)).toBeUndefined();
  });
});
