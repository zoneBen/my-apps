import { defineStore } from 'pinia'
import { apiRequest, ApiError, setCsrfToken } from '../api/http'

interface AdminInfo {
  username: string
}

interface AuthResponse {
  admin: AdminInfo
  csrf_token: string
}

export const useAuthStore = defineStore('auth', {
  state: () => ({
    admin: null as AdminInfo | null,
    csrfToken: '',
    loaded: false,
  }),
  getters: {
    isAuthenticated: (state): boolean => state.admin !== null,
  },
  actions: {
    async ensureSession(): Promise<boolean> {
      if (this.loaded) return this.isAuthenticated
      this.loaded = true
      try {
        const { data } = await apiRequest<AuthResponse>('/api/v1/admin/auth/me')
        this.admin = data.admin
        this.csrfToken = data.csrf_token
        setCsrfToken(data.csrf_token)
      } catch (error: unknown) {
        if (!(error instanceof ApiError) || (error.status !== 401 && error.status !== 404)) {
          // Unexpected errors are treated as unauthenticated for navigation safety.
        }
        this.admin = null
        this.csrfToken = ''
        setCsrfToken('')
      }
      return this.isAuthenticated
    },
    async login(username: string, password: string, totpCode?: string): Promise<void> {
      const { data } = await apiRequest<AuthResponse>('/api/v1/admin/auth/login', {
        method: 'POST',
        body: JSON.stringify({ username, password, totp_code: totpCode || undefined }),
      })
      this.admin = data.admin
      this.csrfToken = data.csrf_token
      setCsrfToken(data.csrf_token)
      this.loaded = true
    },
    async logout(): Promise<void> {
      try {
        await apiRequest('/api/v1/admin/auth/logout', {
          method: 'POST',
          headers: this.csrfToken ? { 'X-CSRF-Token': this.csrfToken } : undefined,
        })
      } catch {
        // Always clear local state even if the server session already expired.
      } finally {
        this.admin = null
        this.csrfToken = ''
        setCsrfToken('')
        this.loaded = true
      }
    },
  },
})
