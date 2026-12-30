import { flushPromises, mount } from '@vue/test-utils';
import ElementPlus, { ElMessage } from 'element-plus';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import ColorPriceCreate from '@/views/color-prices/create.vue';
import { createColorPrice, getColorPrice } from '@/api/color-price';

vi.unmock('element-plus');

const push = vi.fn();
const back = vi.fn();

vi.mock('vue-router', () => ({
  useRouter: () => ({ push, back }),
}));

vi.mock('@/composables/useBreakpoint', () => ({
  useBreakpoint: () => ({ width: { value: 1200 } }),
}));

vi.mock('@/api/color-price', () => ({
  createColorPrice: vi.fn(),
  getColorPrice: vi.fn(),
  formatPrice: (price: string | number, currency: string = 'CNY') => `${currency} ${price}`,
}));

const mountForm = () =>
  mount(ColorPriceCreate, {
    global: {
      plugins: [ElementPlus],
      mocks: { $router: { back } },
      stubs: {
        ElDatePicker: true,
        ElSelect: true,
        ElOption: true,
      },
    },
  });

const fillRequiredFields = async (wrapper: ReturnType<typeof mountForm>) => {
  const inputs = wrapper.findAll('input');
  await inputs[0]!.setValue('2');
  await inputs[1]!.setValue('3');
  await inputs[2]!.setValue('15.50');
  wrapper.findComponent({ name: 'ElDatePicker' }).vm.$emit('update:modelValue', '2026-11-29');
  await inputs[3]!.setValue('5');
  await inputs[4]!.setValue('10');
  await inputs[5]!.setValue('100');
};

const numericInputIndexes = {
  product_id: 0,
  color_id: 1,
  base_price: 2,
  customer_id: 3,
  min_quantity: 4,
  max_quantity: 5,
  priority: 6,
} as const;

describe('色价创建页数值输入', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.clearAllMocks();
    vi.spyOn(ElMessage, 'success').mockImplementation(() => ({}) as never);
    vi.spyOn(ElMessage, 'error').mockImplementation(() => ({}) as never);
    vi.mocked(createColorPrice).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { id: 77 },
    });
    vi.mocked(getColorPrice).mockResolvedValue({
      code: 200,
      message: 'success',
      data: { id: 77, base_price: '15.50', currency: 'CNY' },
    });
  });

  it.each([
    ['product_id', 'abc'],
    ['color_id', '1.5'],
    ['base_price', 'abc'],
    ['customer_id', 'abc'],
    ['min_quantity', '-1'],
    ['max_quantity', '9.999'],
    ['priority', 'abc'],
    ['base_price', '1e-3'],
    ['base_price', '0x10'],
  ])('非法 %s=%s 在校验失败时不得提交', async (field, value) => {
    const wrapper = mountForm();
    await fillRequiredFields(wrapper);
    await wrapper
      .findAll('input')
      [numericInputIndexes[field as keyof typeof numericInputIndexes]]!.setValue(value);

    await wrapper.findAll('button')[0]!.trigger('click');
    await flushPromises();

    expect(createColorPrice).not.toHaveBeenCalled();
    expect(push).not.toHaveBeenCalled();
    expect(ElMessage.error).toHaveBeenCalledTimes(1);
    wrapper.unmount();
  });

  it.each(['', '   '])('合法文本输入按数字 DTO 提交，可选数值空值 %j 保持 null', async empty => {
    const wrapper = mountForm();
    await fillRequiredFields(wrapper);
    const inputs = wrapper.findAll('input');
    await inputs[numericInputIndexes.customer_id]!.setValue(empty);
    await inputs[numericInputIndexes.min_quantity]!.setValue(empty);
    await inputs[numericInputIndexes.max_quantity]!.setValue(empty);

    await wrapper.findAll('button')[0]!.trigger('click');
    await flushPromises();
    await flushPromises();

    expect(createColorPrice).toHaveBeenCalledWith(
      expect.objectContaining({
        product_id: 2,
        color_id: 3,
        base_price: 15.5,
        customer_id: null,
        min_quantity: null,
        max_quantity: null,
        priority: 0,
      })
    );
    // 创建成功不再自动跳转：展示成功提示与「查看详情」入口，由用户决定去向
    expect(push).not.toHaveBeenCalled();
    expect(wrapper.text()).toContain('查看详情');
    wrapper.unmount();
  });
});
