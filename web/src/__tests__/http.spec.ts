import { afterEach, describe, expect, it, vi } from 'vitest'
import { apiRequest, ApiError, getErrorMessage, setCsrfToken } from '../api/http'

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

const okEnvelope = {
  success: true,
  data: { value: 42 },
  error: null,
  meta: { request_id: 'req-1' },
}

afterEach(() => {
  vi.unstubAllGlobals()
  setCsrfToken('')
})

describe('apiRequest', () => {
  it('unwraps successful envelopes and sends same-origin credentials', async () => {
    const fetchMock = vi.fn().mockResolvedValue(jsonResponse(okEnvelope))
    vi.stubGlobal('fetch', fetchMock)

    const result = await apiRequest<{ value: number }>('/api/v1/public/home')
    expect(result.data).toEqual({ value: 42 })
    expect(result.meta.request_id).toBe('req-1')

    const [path, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect(path).toBe('/api/v1/public/home')
    expect(init.method).toBe('GET')
    expect(init.credentials).toBe('same-origin')
  })

  it('sets JSON content type for JSON bodies and CSRF header for unsafe methods', async () => {
    const fetchMock = vi.fn().mockResolvedValue(jsonResponse(okEnvelope))
    vi.stubGlobal('fetch', fetchMock)
    setCsrfToken('csrf-token-123')

    await apiRequest('/api/v1/admin/products', {
      method: 'POST',
      body: JSON.stringify({ name: 'demo' }),
    })

    const [, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    const headers = init.headers as Headers
    expect(headers.get('Content-Type')).toBe('application/json')
    expect(headers.get('X-CSRF-Token')).toBe('csrf-token-123')
  })

  it('does not attach CSRF token to GET requests', async () => {
    const fetchMock = vi.fn().mockResolvedValue(jsonResponse(okEnvelope))
    vi.stubGlobal('fetch', fetchMock)
    setCsrfToken('csrf-token-123')

    await apiRequest('/api/v1/admin/products')
    const [, init] = fetchMock.mock.calls[0] as [string, RequestInit]
    expect((init.headers as Headers).get('X-CSRF-Token')).toBeNull()
  })

  it('maps error envelopes to ApiError with code, status, details and request id', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse(
          {
            success: false,
            data: null,
            error: {
              code: 'VALIDATION_ERROR',
              message: '字段校验失败',
              details: [{ field: 'version' }],
            },
            meta: { request_id: 'req-error' },
          },
          422,
        ),
      ),
    )

    await expect(apiRequest('/api/v1/admin/products', { method: 'POST' })).rejects.toMatchObject({
      name: 'ApiError',
      status: 422,
      code: 'VALIDATION_ERROR',
      message: '字段校验失败',
      details: [{ field: 'version' }],
      requestId: 'req-error',
    })
  })

  it('maps network failures to NETWORK_ERROR', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('connection refused')))

    try {
      await apiRequest('/api/v1/public/home')
      throw new Error('expected rejection')
    } catch (error: unknown) {
      expect(error).toBeInstanceOf(ApiError)
      expect((error as ApiError).code).toBe('NETWORK_ERROR')
      expect(getErrorMessage(error)).toContain('connection refused')
    }
  })

  it('treats 204 No Content responses as successful empty results', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response(null, { status: 204 })))
    const result = await apiRequest<void>('/api/v1/admin/categories/1', { method: 'DELETE' })
    expect(result.data).toBeUndefined()
    expect(result.meta).toEqual({})
  })

  it('handles non-JSON error responses and getErrorMessage for unknown values', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('not json', { status: 500 })))
    await expect(apiRequest('/api/v1/public/home')).rejects.toMatchObject({
      status: 500,
      code: 'HTTP_ERROR',
    })
    expect(getErrorMessage('plain failure')).toBe('发生未知错误')
    expect(getErrorMessage(new Error('boom'))).toBe('boom')
    expect(getErrorMessage(null)).toBe('')
    expect(getErrorMessage(undefined)).toBe('')
  })
})
