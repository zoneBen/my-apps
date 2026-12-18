import { completeUpload, getUploadStatus, initUpload, type FileDto } from './admin'
import { ApiError, getCsrfToken } from './http'

export class UploadError extends Error {
  readonly uploadId?: string

  constructor(message: string, uploadId?: string) {
    super(message)
    this.name = 'UploadError'
    this.uploadId = uploadId
  }
}

export interface UploadOptions {
  purpose: string
  uploadId?: string
  onProgress?: (percent: number, phase: 'hashing' | 'uploading' | 'completing') => void
  signal?: AbortSignal
}

const HASH_CHUNK_LABEL = 'hashing'

async function sha256Hex(buffer: ArrayBuffer): Promise<string> {
  if (typeof crypto === 'undefined' || !crypto.subtle) {
    throw new Error('当前浏览器不支持 SHA-256 校验（请使用 HTTPS 或 localhost）')
  }
  const digest = await crypto.subtle.digest('SHA-256', buffer)
  return Array.from(new Uint8Array(digest))
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('')
}

function isAbortError(error: unknown): boolean {
  return typeof error === 'object' && error !== null && (error as { name?: string }).name === 'AbortError'
}

function isPermanentClientError(status: number): boolean {
  return status >= 400 && status < 500 && status !== 408 && status !== 429
}

async function putChunk(
  uploadId: string,
  index: number,
  blob: Blob,
  signal?: AbortSignal,
): Promise<void> {
  let lastError: unknown
  for (let attempt = 0; attempt < 3; attempt += 1) {
    try {
      const headers: Record<string, string> = { 'Content-Type': 'application/octet-stream' }
      const csrf = getCsrfToken()
      if (csrf) headers['X-CSRF-Token'] = csrf
      const response = await fetch(`/api/v1/admin/uploads/${uploadId}/chunks/${index}`, {
        method: 'PUT',
        body: blob,
        headers,
        credentials: 'same-origin',
        signal,
      })
      if (response.ok) return
      let message = `分片 ${index} 上传失败（HTTP ${response.status}）`
      let code = 'HTTP_ERROR'
      try {
        const payload = (await response.json()) as {
          error?: { code?: string; message?: string }
        }
        if (payload.error?.message) message = payload.error.message
        if (payload.error?.code) code = payload.error.code
      } catch {
        // Non-JSON error body.
      }
      const apiError = new ApiError(response.status, code, message)
      if (isPermanentClientError(response.status)) throw apiError
      lastError = apiError
    } catch (error: unknown) {
      if (isAbortError(error)) throw error
      if (error instanceof ApiError && isPermanentClientError(error.status)) throw error
      lastError = error
    }
    if (attempt < 2) {
      await new Promise((resolve) => window.setTimeout(resolve, 400 * 2 ** attempt))
    }
  }
  throw lastError instanceof Error ? lastError : new Error(`分片 ${index} 上传失败`)
}

/**
 * Upload a file with SHA-256 verification, 3-way chunk concurrency, retries and
 * resumable status. Pass `uploadId` to resume an interrupted upload.
 */
export async function uploadFile(file: File, options: UploadOptions): Promise<FileDto> {
  const { purpose, onProgress, signal } = options
  onProgress?.(0, HASH_CHUNK_LABEL)
  const sha256 = await sha256Hex(await file.arrayBuffer())

  let uploadId: string
  let chunkSize: number
  let totalChunks: number
  let uploaded: number[]

  if (options.uploadId) {
    uploadId = options.uploadId
    const status = await getUploadStatus(uploadId)
    if (status.status === 'completed') {
      onProgress?.(100, 'completing')
      return completeUpload(uploadId)
    }
    chunkSize = status.chunk_size
    totalChunks = status.total_chunks
    uploaded = status.uploaded_chunks
  } else {
    const init = await initUpload({
      filename: file.name,
      content_type: file.type || 'application/octet-stream',
      size_bytes: file.size,
      sha256,
      purpose,
    })
    uploadId = init.upload_id
    chunkSize = init.chunk_size
    totalChunks = init.total_chunks
    uploaded = init.uploaded_chunks
  }

  const missing: number[] = []
  for (let index = 0; index < totalChunks; index += 1) {
    if (!uploaded.includes(index)) missing.push(index)
  }
  if (missing.length === 0) {
    onProgress?.(100, 'completing')
    try {
      return await completeUpload(uploadId)
    } catch (error: unknown) {
      throw new UploadError(error instanceof Error ? error.message : '完成上传失败', uploadId)
    }
  }

  let completed = totalChunks - missing.length
  const report = (): void => {
    onProgress?.(Math.round((completed / totalChunks) * 100), 'uploading')
  }
  report()

  let cursor = 0
  let firstFailure: unknown = null
  const worker = async (): Promise<void> => {
    while (firstFailure === null) {
      const index = missing[cursor]
      cursor += 1
      if (index === undefined) break
      const start = index * chunkSize
      const end = Math.min(file.size, start + chunkSize)
      try {
        await putChunk(uploadId, index, file.slice(start, end), signal)
      } catch (error: unknown) {
        firstFailure = error
        break
      }
      completed += 1
      report()
    }
  }

  await Promise.all(Array.from({ length: Math.min(3, missing.length) }, () => worker()))
  if (firstFailure !== null) {
    if (isAbortError(firstFailure)) throw new UploadError('上传已取消', uploadId)
    const message = firstFailure instanceof Error ? firstFailure.message : '上传分片失败'
    throw new UploadError(message, uploadId)
  }

  onProgress?.(100, 'completing')
  try {
    return await completeUpload(uploadId)
  } catch (error: unknown) {
    throw new UploadError(error instanceof Error ? error.message : '完成上传失败', uploadId)
  }
}
