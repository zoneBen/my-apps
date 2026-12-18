import { defineStore } from 'pinia'

const STORAGE_KEY = 'apphub_vid'
const VISITOR_PATTERN = /^[0-9a-fA-F-]{16,64}$/

function createVisitorId(): string {
  const bytes = new Uint8Array(16)
  if (typeof crypto !== 'undefined' && typeof crypto.getRandomValues === 'function') {
    crypto.getRandomValues(bytes)
  } else {
    for (let index = 0; index < bytes.length; index += 1) {
      bytes[index] = Math.floor(Math.random() * 256)
    }
  }
  return Array.from(bytes)
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('')
}

function isValidVisitorId(value: string | null): value is string {
  return value !== null && VISITOR_PATTERN.test(value)
}

export const useVisitorStore = defineStore('visitor', {
  state: () => ({
    visitorId: '',
  }),
  actions: {
    ensure(): string {
      if (isValidVisitorId(this.visitorId)) return this.visitorId
      let id: string | null = null
      try {
        id = localStorage.getItem(STORAGE_KEY)
      } catch {
        id = null
      }
      if (!isValidVisitorId(id)) {
        id = createVisitorId()
        try {
          localStorage.setItem(STORAGE_KEY, id)
        } catch {
          // Storage may be unavailable (private mode); the in-memory id still works.
        }
      }
      this.visitorId = id
      return id
    },
  },
})
