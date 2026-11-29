import { beforeEach, describe, expect, it, vi } from 'vitest'

const { download, writeFile, openDocument } = vi.hoisted(() => ({
  download: vi.fn(),
  writeFile: vi.fn(),
  openDocument: vi.fn(),
}))
vi.mock('../../src/shared/api/client', () => ({ apiClient: { download } }))
vi.stubGlobal('wx', { env: { USER_DATA_PATH: '/data' } })
vi.stubGlobal('uni', {
  getFileSystemManager: () => ({ writeFile }),
  openDocument,
})

import { downloadDocument, previewDocument } from '../../src/features/printing/documents'

describe('print documents', () => {
  beforeEach(() => {
    download.mockReset()
    writeFile.mockReset()
    openDocument.mockReset()
  })

  it('downloads a real document and derives a safe file extension', async () => {
    const data = new Uint8Array([1, 2]).buffer
    download.mockResolvedValue({
      data,
      contentType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    })

    await expect(
      downloadDocument('/api/v1/erp/sales/orders/{id}/print', { id: 7 }, 'SO/2026:007'),
    ).resolves.toEqual({
      data,
      contentType: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
      fileName: 'SO_2026_007.docx',
    })
    expect(download).toHaveBeenCalledWith('/api/v1/erp/sales/orders/{id}/print', {
      pathParams: { id: 7 },
    })
  })

  it('writes bytes locally and opens the document preview', async () => {
    const data = new Uint8Array([3, 4]).buffer
    writeFile.mockImplementation(({ success }) => success())
    openDocument.mockImplementation(({ success }) => success())

    await expect(
      previewDocument({ data, contentType: 'application/pdf', fileName: 'SO-7.pdf' }),
    ).resolves.toBe('/data/SO-7.pdf')
    expect(writeFile).toHaveBeenCalledWith(
      expect.objectContaining({ filePath: '/data/SO-7.pdf', data, encoding: 'binary' }),
    )
    expect(openDocument).toHaveBeenCalledWith(
      expect.objectContaining({ filePath: '/data/SO-7.pdf', fileType: 'pdf', showMenu: true }),
    )
  })

  it('rejects unsupported content instead of inventing a file type', async () => {
    download.mockResolvedValue({ data: new ArrayBuffer(1), contentType: 'text/html' })

    await expect(
      downloadDocument('/api/v1/erp/sales/orders/{id}/print', { id: 7 }, 'SO-7'),
    ).rejects.toMatchObject({ code: 'INVALID_RESPONSE' })
  })
})
