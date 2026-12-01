import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { apiClient } from '../../src/shared/api/client'
import { AppError, isAppError } from '../../src/shared/api/response'
import { createTranslator, dictionaries, type MessageKey } from '../../src/shared/i18n'
import { normalizePaginatedEnvelope, normalizeSalesReturnStatus } from '../../src/shared/trade'

const request = vi.fn()
vi.stubGlobal('uni', {
  request,
  getStorageSync: () => undefined,
  setStorageSync: () => undefined,
  removeStorageSync: () => undefined,
})

const contractsSource = readFileSync(resolve(process.cwd(), 'src/shared/api/contracts.ts'), 'utf8')

describe('shared API contract baseline', () => {
  it('exposes only /api/v1/erp paths in shared contracts', () => {
    expect(contractsSource).not.toMatch(/['"`]\/(?:app-api|oauth-api)\//)
    expect(contractsSource).toContain("API_BASE_PATH = '/api/v1/erp'")
  })

  it('accepts only the backend pagination envelope and never probes legacy keys', () => {
    const valid = { items: [{ id: 1 }], total: 1, page: 1, page_size: 20 }
    expect(normalizePaginatedEnvelope(valid)).toEqual(valid)

    const legacy = { content: [{ id: 1 }], pageNo: 1, totalPage: 1 }
    expect(() => normalizePaginatedEnvelope(legacy)).toThrow(
      'Paginated response is missing items array',
    )
    expect(() => normalizePaginatedEnvelope({ ...valid, page_size: undefined })).toThrow(
      'Paginated response page_size must be a positive integer',
    )
    expect(() => normalizePaginatedEnvelope({ ...valid, total: -1 })).toThrow(
      'Paginated response total must be a non-negative integer',
    )
  })

  it('keeps backend status tokens case-sensitive with explicit rejection', () => {
    expect(normalizeSalesReturnStatus('SUBMITTED')).toBe('SUBMITTED')
    expect(() => normalizeSalesReturnStatus('submitted')).toThrow(
      'Unknown sales return status: submitted',
    )
  })

  it('validates paginated responses at the client boundary', async () => {
    const envelope = { items: [{ id: 1 }], total: 1, page: 1, page_size: 20 }
    request.mockResolvedValueOnce({
      statusCode: 200,
      data: { code: 200, data: envelope },
      header: {},
    })
    await expect(apiClient.getPaginated('/api/v1/erp/products')).resolves.toEqual(envelope)

    request.mockResolvedValueOnce({
      statusCode: 200,
      data: { code: 200, data: { content: [], pageNo: 1, totalPage: 0 } },
      header: {},
    })
    await expect(apiClient.getPaginated('/api/v1/erp/products')).rejects.toThrow(
      'Paginated response is missing items array',
    )
  })

  it('converts malformed paginated payloads into the shared AppError model', async () => {
    request.mockResolvedValueOnce({
      statusCode: 200,
      data: { code: 200, data: { content: [], pageNo: 1, totalPage: 0 } },
      header: {},
    })
    const failure = await apiClient
      .getPaginated('/api/v1/erp/products')
      .catch((cause: unknown) => cause)

    expect(isAppError(failure)).toBe(true)
    expect(failure).toBeInstanceOf(AppError)
    expect(failure).toMatchObject({ code: 'INVALID_RESPONSE', name: 'AppError' })
    expect((failure as Error).message).toContain('Paginated response is missing items array')

    request.mockResolvedValueOnce({
      statusCode: 200,
      data: { code: 200, data: { items: [], total: 0, page: 1, page_size: '20' } },
      header: {},
    })
    const typeFailure = await apiClient
      .getPaginated('/api/v1/erp/products')
      .catch((cause: unknown) => cause)

    expect(isAppError(typeFailure)).toBe(true)
    expect(typeFailure).toMatchObject({ code: 'INVALID_RESPONSE' })
    expect((typeFailure as Error).message).toContain('Paginated response page_size must be')
  })
})

describe('shared component translations', () => {
  const sharedSections = [
    'remoteSelect',
    'fieldGroup',
    'chartPanel',
    'uploadField',
    'paginationBar',
  ] as const

  it('defines every shared component key in both locales', () => {
    const zh = dictionaries['zh-CN']
    const en = dictionaries['en-US']
    expect(Object.keys(zh).sort()).toEqual(Object.keys(en).sort())

    for (const section of sharedSections) {
      const zhLeaves = Object.keys(zh[section]).sort()
      expect(Object.keys(en[section]).sort()).toEqual(zhLeaves)
      for (const leaf of zhLeaves) {
        const key = `${section}.${leaf}` as MessageKey
        expect(createTranslator('zh-CN')(key)).not.toBe('')
        expect(createTranslator('en-US')(key)).not.toBe('')
      }
    }
  })
})
