import { apiClient, type DownloadedFile } from '../../shared/api/client'
import type { ApiPathParams } from '../../shared/api/path'
import { AppError } from '../../shared/api/response'

const EXTENSIONS: Readonly<Record<string, string>> = {
  'application/pdf': 'pdf',
  'application/msword': 'doc',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document': 'docx',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet': 'xlsx',
}

export interface PrintableDocument extends DownloadedFile {
  fileName: string
}

function extensionFor(contentType: string): string {
  const normalized = contentType.split(';')[0]?.trim().toLowerCase() ?? ''
  const extension = EXTENSIONS[normalized]
  if (!extension) {
    throw new AppError({
      code: 'INVALID_RESPONSE',
      message: `Unsupported print document content type: ${normalized || 'missing'}`,
    })
  }
  return extension
}

export async function downloadDocument(
  path: string,
  pathParams: ApiPathParams,
  baseName: string,
): Promise<PrintableDocument> {
  const file = await apiClient.download(path, { pathParams })
  const safeName = baseName.replace(/[^A-Za-z0-9_-]/g, '_').slice(0, 80) || 'document'
  return { ...file, fileName: `${safeName}.${extensionFor(file.contentType)}` }
}

export async function previewDocument(document: PrintableDocument): Promise<string> {
  const wxRuntime = (globalThis as unknown as { wx: { env: { USER_DATA_PATH: string } } }).wx
  const filePath = `${wxRuntime.env.USER_DATA_PATH}/${document.fileName}`
  const fileSystem = uni.getFileSystemManager()
  await new Promise<void>((resolve, reject) => {
    fileSystem.writeFile({
      filePath,
      data: document.data,
      encoding: 'binary',
      success: () => resolve(),
      fail: (error) => reject(error),
    })
  })
  await new Promise<void>((resolve, reject) => {
    uni.openDocument({
      filePath,
      fileType: extensionFor(document.contentType),
      showMenu: true,
      success: () => resolve(),
      fail: (error) => reject(error),
    })
  })
  return filePath
}
