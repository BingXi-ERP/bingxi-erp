import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import StateView from '../../src/shared/ui/StateView.vue'
import { AppError } from '../../src/shared/api/response'
import { errorStateMessageKey } from '../../src/shared/api/client'
import { zhCN } from '../../src/shared/i18n/zh-CN'

describe('StateView hard failure states', () => {
  const failureCases = [
    [401, 'unauthorized'],
    [403, 'forbidden'],
    [404, 'notFound'],
    [422, 'validation'],
    [500, 'server'],
  ] as const

  it.each(failureCases)(
    'renders a hard failure state for HTTP %i and never the empty state',
    async (httpStatus, key) => {
      const error = new AppError({
        code: 'CUSTOM_STATUS_CODE',
        message: 'raw failure message',
        httpStatus,
      })
      const wrapper = mount(StateView, { props: { status: 'error', error } })

      expect(wrapper.text()).toContain(zhCN.stateView.errors[key])
      expect(wrapper.text()).not.toContain(zhCN.stateView.empty)
      expect(wrapper.text()).not.toContain('raw failure message')
    },
  )

  it('prefers the backend string code over the HTTP status fallback', () => {
    const error = new AppError({
      code: 'FORBIDDEN',
      message: 'raw failure message',
      httpStatus: 500,
    })
    expect(errorStateMessageKey(error)).toBe('stateView.errors.forbidden')
  })

  it('keeps an explicit message override without falling back to the empty state', () => {
    const error = new AppError({ code: 'FORBIDDEN', message: 'raw failure message' })
    const wrapper = mount(StateView, {
      props: { status: 'error', message: '自定义失败文案', error },
    })

    expect(wrapper.text()).toContain('自定义失败文案')
    expect(wrapper.text()).not.toContain(zhCN.stateView.empty)
  })

  it('maps non-AppError values to the unknown state instead of the empty state', () => {
    expect(errorStateMessageKey(new Error('plain error'))).toBe('stateView.errors.unknown')
    const wrapper = mount(StateView, {
      props: { status: 'error', error: new Error('plain error') },
    })
    expect(wrapper.text()).toContain(zhCN.stateView.errors.unknown)
    expect(wrapper.text()).not.toContain(zhCN.stateView.empty)
  })
})
