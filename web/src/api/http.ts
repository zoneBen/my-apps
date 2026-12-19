export interface PaginationMeta {
  page: number
  page_size: number
  total: number
  total_pages: number
}

export interface ApiMeta {
  request_id?: string
  pagination?: PaginationMeta
}

export interface ApiErrorBody {
  code: string
  message: string
  details?: unknown
}

export interface ApiEnvelope<T> {
  success: boolean
  data: T | null
  error: ApiErrorBody | null
  meta: ApiMeta
}

export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly details?: unknown
  readonly requestId?: string

  constructor(
    status: number,
    code: string,
    message: string,
    details?: unknown,
    requestId?: string,
  ) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.details = details
    this.requestId = requestId
  }
}

export interface RequestOptions {
  method?: string
  body?: BodyInit | null
  headers?: HeadersInit
  signal?: AbortSignal
}

export interface ApiResult<T> {
  data: T
  meta: ApiMeta
}

let csrfToken = ''

export function setCsrfToken(token: string): void {
  csrfToken = token
}

export function getCsrfToken(): string {
  return csrfToken
}

export async function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<ApiResult<T>> {
  const method = (options.method ?? 'GET').toUpperCase()
  const headers = new Headers(options.headers)
  const isFormData = typeof FormData !== 'undefined' && options.body instanceof FormData
  if (options.body !== undefined && options.body !== null && !isFormData && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json')
  }
  if (!['GET', 'HEAD', 'OPTIONS'].includes(method) && csrfToken && !headers.has('X-CSRF-Token')) {
    headers.set('X-CSRF-Token', csrfToken)
  }

  let response: Response
  try {
    response = await fetch(path, {
      method,
      body: options.body,
      headers,
      signal: options.signal,
      credentials: 'same-origin',
    })
  } catch (error: unknown) {
    const message = error instanceof Error ? error.message : '网络请求失败'
    throw new ApiError(0, 'NETWORK_ERROR', `无法连接到服务器：${message}`)
  }

  const noContent = response.status === 204 || response.status === 205
  let payload: ApiEnvelope<T> | null = null
  if (!noContent) {
    try {
      payload = (await response.json()) as ApiEnvelope<T>
    } catch {
      payload = null
    }
  }

  if (!response.ok || (!noContent && !payload?.success)) {
    const error = payload?.error
    throw new ApiError(
      response.status,
      error?.code ?? 'HTTP_ERROR',
      error?.message ?? `请求失败（HTTP ${response.status}）`,
      error?.details,
      payload?.meta?.request_id,
    )
  }

  return {
    data: (noContent ? undefined : payload?.data) as T,
    meta: payload?.meta ?? {},
  }
}

export function getErrorMessage(error: unknown): string {
  if (error === null || error === undefined) return ''
  if (error instanceof ApiError) return error.message
  if (error instanceof Error) return error.message
  return '发生未知错误'
}
