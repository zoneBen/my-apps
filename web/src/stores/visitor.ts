import { defineStore } from 'pinia'

const STORAGE_KEY = 'apphub_vid'

function createVisitorId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `v-${Date.now()}-${Math.random().toString(16).slice(2)}`
}

export const useVisitorStore = defineStore('visitor', {
  state: () => ({
    visitorId: '',
  }),
  actions: {
    ensure(): string {
      if (this.visitorId) return this.visitorId
      let id: string | null = null
      try {
        id = localStorage.getItem(STORAGE_KEY)
      } catch {
        id = null
      }
      if (!id) {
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
