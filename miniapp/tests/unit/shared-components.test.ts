import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import ChartPanel from '../../src/shared/components/ChartPanel.vue'
import FieldGroup from '../../src/shared/components/FieldGroup.vue'
import PaginationBar from '../../src/shared/components/PaginationBar.vue'
import RemoteSelect from '../../src/shared/components/RemoteSelect.vue'
import UploadField from '../../src/shared/components/UploadField.vue'
import DetailPageTemplate from '../../src/shared/ui/templates/DetailPageTemplate.vue'
import FormPageTemplate from '../../src/shared/ui/templates/FormPageTemplate.vue'
import ListPageTemplate from '../../src/shared/ui/templates/ListPageTemplate.vue'

const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined)

beforeEach(() => {
  errorSpy.mockClear()
})

describe('RemoteSelect', () => {
  it('loads options through an injected async loader and emits the selected id', async () => {
    const loader = vi.fn().mockResolvedValue([{ id: 1, label: 'Supplier A' }])
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: null },
    })
    await flushPromises()

    expect(loader).toHaveBeenCalledWith('')
    await wrapper.get('[data-test="option-1"]').trigger('click')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([1])
  })

  it('reloads with the typed keyword and marks the currently selected option', async () => {
    const loader = vi
      .fn()
      .mockImplementation(async (keyword: string) =>
        keyword === '' ? [{ id: 1, label: 'Supplier A' }] : [{ id: 2, label: 'Supplier B' }],
      )
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: 2 },
    })
    await flushPromises()
    expect(wrapper.find('[data-test="option-1"]').exists()).toBe(true)

    await wrapper.get('[data-test="keyword"]').setValue('B')
    await flushPromises()

    expect(loader).toHaveBeenLastCalledWith('B')
    expect(wrapper.find('[data-test="option-2"]').classes()).toContain(
      'remote-select__option--active',
    )
    expect(wrapper.find('[data-test="option-1"]').exists()).toBe(false)
  })

  it('surfaces loader failures with a retry instead of silently showing an empty list', async () => {
    const loader = vi
      .fn()
      .mockRejectedValueOnce(new Error('upstream down'))
      .mockResolvedValueOnce([{ id: 3, label: 'Supplier C' }])
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: null },
    })
    await flushPromises()

    expect(wrapper.get('[data-test="error-message"]').text()).toBe('选项加载失败，请重试')
    expect(errorSpy).toHaveBeenCalledWith('[miniapp] remoteSelect.load_failed', {
      reason: 'upstream down',
    })

    await wrapper.get('[data-test="retry"]').trigger('click')
    await flushPromises()

    expect(wrapper.find('[data-test="error"]').exists()).toBe(false)
    expect(wrapper.find('[data-test="option-3"]').exists()).toBe(true)
  })
  it('rejects a non-array loader payload instead of falling back to an empty option list', async () => {
    const loader = vi.fn().mockResolvedValueOnce({ items: [{ id: 1, label: 'Supplier A' }] })
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: null },
    })
    await flushPromises()

    expect(wrapper.find('[data-test="error"]').exists()).toBe(true)
    expect(wrapper.find('[data-test="empty"]').exists()).toBe(false)
    expect(errorSpy).toHaveBeenCalledWith('[miniapp] remoteSelect.load_failed', {
      reason: 'RemoteSelect loader must resolve to an array of options',
    })
  })

  it('rejects loader options with missing keys or wrong types on every load', async () => {
    const loader = vi
      .fn()
      .mockResolvedValueOnce([{ id: 1 }])
      .mockResolvedValueOnce([
        { id: 1, label: 'Supplier A' },
        { id: '2', label: 'Supplier B' },
      ])
    const wrapper = mount(RemoteSelect, {
      props: { loader, modelValue: null },
    })
    await flushPromises()

    expect(wrapper.find('[data-test="error-message"]').text()).toBe('选项加载失败，请重试')
    expect(wrapper.findAll('[data-test^="option-"]')).toHaveLength(0)
    expect(errorSpy).toHaveBeenCalledWith('[miniapp] remoteSelect.load_failed', {
      reason: 'RemoteSelect loader option 0 must contain an integer id and a string label',
    })

    await wrapper.get('[data-test="retry"]').trigger('click')
    await flushPromises()

    expect(wrapper.find('[data-test="error"]').exists()).toBe(true)
    expect(errorSpy).toHaveBeenCalledWith('[miniapp] remoteSelect.load_failed', {
      reason: 'RemoteSelect loader option 1 must contain an integer id and a string label',
    })
  })
})

describe('FieldGroup', () => {
  it('renders the translated label, required marker and validation message', () => {
    const wrapper = mount(FieldGroup, {
      props: {
        labelKey: 'customers.name',
        errorKey: 'customers.nameRequired',
        required: true,
      },
      slots: { default: '<view data-test="field">input</view>' },
    })

    expect(wrapper.text()).toContain('客户名称')
    expect(wrapper.get('[data-test="required"]').text()).toBe('必填')
    expect(wrapper.get('[data-test="error"]').text()).toBe('请输入客户名称')
    expect(wrapper.find('[data-test="field"]').exists()).toBe(true)
  })

  it('omits the error area when no validation message is supplied', () => {
    const wrapper = mount(FieldGroup, { props: { labelKey: 'customers.name' } })
    expect(wrapper.find('[data-test="error"]').exists()).toBe(false)
    expect(wrapper.find('[data-test="required"]').exists()).toBe(false)
  })
})

describe('ChartPanel', () => {
  it('renders sanitized string values without converting Decimal strings', () => {
    const wrapper = mount(ChartPanel, {
      props: {
        titleKey: 'workspace.totalSales',
        rows: [
          { label: 'January', value: '1250.00' },
          { label: 'February', value: '0.5' },
        ],
      },
    })

    expect(wrapper.get('[data-test="chart-row-0"]').text()).toContain('1250.00')
    expect(wrapper.get('[data-test="chart-row-1"]').text()).toContain('0.5')
    expect(wrapper.find('[data-test="empty"]').exists()).toBe(false)
  })

  it('shows the translated empty state and rejects unsanitized values', () => {
    const empty = mount(ChartPanel, { props: { rows: [] } })
    expect(empty.get('[data-test="empty"]').text()).toBe('暂无图表数据')

    expect(() =>
      mount(ChartPanel, { props: { rows: [{ label: 'Bad', value: 12 as unknown as string }] } }),
    ).toThrow('ChartPanel row 0 must contain string label and value')
  })
})

describe('UploadField', () => {
  it('uploads through injected services and emits the returned file identifier', async () => {
    const pickFile = vi.fn().mockResolvedValue('/tmp/chosen-file')
    const upload = vi.fn().mockResolvedValue('https://erp.example.test/files/1')
    const wrapper = mount(UploadField, {
      props: { pickFile, upload, modelValue: null },
    })

    await wrapper.get('[data-test="pick"]').trigger('click')
    await flushPromises()

    expect(pickFile).toHaveBeenCalled()
    expect(upload).toHaveBeenCalledWith('/tmp/chosen-file')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual(['https://erp.example.test/files/1'])

    await wrapper.setProps({ modelValue: 'https://erp.example.test/files/1' })
    expect(wrapper.get('[data-test="value"]').text()).toBe('https://erp.example.test/files/1')
  })

  it('logs and displays upload failures, and emits null when cleared', async () => {
    const pickFile = vi.fn().mockResolvedValue('/tmp/chosen-file')
    const upload = vi.fn().mockRejectedValue(new Error('network down'))
    const wrapper = mount(UploadField, {
      props: { pickFile, upload, modelValue: 'https://erp.example.test/files/old' },
    })

    await wrapper.get('[data-test="pick"]').trigger('click')
    await flushPromises()

    expect(wrapper.get('[data-test="error"]').text()).toBe('上传失败，请重试')
    expect(errorSpy).toHaveBeenCalledWith('[miniapp] uploadField.upload_failed', {
      reason: 'network down',
    })
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()

    await wrapper.get('[data-test="clear"]').trigger('click')
    expect(wrapper.emitted('update:modelValue')?.[0]).toEqual([null])
  })
})

describe('PaginationBar', () => {
  it('emits page and page_size changes from the pagination controls', async () => {
    const wrapper = mount(PaginationBar, {
      props: { page: 2, page_size: 10, total: 35 },
    })

    expect(wrapper.get('[data-test="summary"]').text()).toContain('2 / 4')

    await wrapper.get('[data-test="previous"]').trigger('click')
    await wrapper.get('[data-test="next"]').trigger('click')
    await wrapper.get('[data-test="page-size-20"]').trigger('click')

    expect(wrapper.emitted('update:page')).toEqual([[1], [3], [1]])
    expect(wrapper.emitted('update:page_size')).toEqual([[20]])
  })

  it('disables boundary controls and rejects invalid pagination values', () => {
    const wrapper = mount(PaginationBar, {
      props: { page: 1, page_size: 10, total: 8 },
    })

    expect(wrapper.get('[data-test="previous"]').attributes('disabled')).toBeDefined()
    expect(wrapper.get('[data-test="next"]').attributes('disabled')).toBeDefined()

    expect(() => mount(PaginationBar, { props: { page: 0, page_size: 10, total: 8 } })).toThrow(
      'page must be a positive integer',
    )
    expect(() => mount(PaginationBar, { props: { page: 1, page_size: 10, total: -1 } })).toThrow(
      'total must be a non-negative integer',
    )
  })
})

describe('page templates with shared controls', () => {
  it('renders an optional pagination area in the list template', () => {
    const wrapper = mount(ListPageTemplate, {
      slots: {
        default: '<view data-test="content">rows</view>',
        pagination: '<view data-test="pagination">pager</view>',
      },
    })

    expect(wrapper.find('[data-test="pagination"]').exists()).toBe(true)
  })

  it('omits the notice area in detail and form templates when unused', () => {
    const detail = mount(DetailPageTemplate, {
      slots: { default: '<view data-test="content">detail</view>' },
    })
    const form = mount(FormPageTemplate, {
      slots: { default: '<view data-test="content">form</view>' },
    })

    expect(detail.find('.detail-page__notice').exists()).toBe(false)
    expect(form.find('.form-page__notice').exists()).toBe(false)
  })
})
