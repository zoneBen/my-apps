import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useVisitorStore } from '../stores/visitor'

beforeEach(() => {
  localStorage.clear()
  setActivePinia(createPinia())
})

describe('visitor store', () => {
  it('generates a hex visitor id and persists it to localStorage', () => {
    const store = useVisitorStore()
    const id = store.ensure()
    expect(id).toMatch(/^[0-9a-f]{32}$/)
    expect(localStorage.getItem('apphub_vid')).toBe(id)
    expect(store.ensure()).toBe(id)
  })

  it('reuses a valid id stored by a previous session', () => {
    const existing = '0193b8f0-0000-4000-8000-000000000001'
    localStorage.setItem('apphub_vid', existing)
    setActivePinia(createPinia())
    expect(useVisitorStore().ensure()).toBe(existing)
  })

  it('replaces legacy or malformed stored ids', () => {
    localStorage.setItem('apphub_vid', 'v-legacy-id')
    const id = useVisitorStore().ensure()
    expect(id).not.toBe('v-legacy-id')
    expect(id).toMatch(/^[0-9a-f]{32}$/)
    expect(localStorage.getItem('apphub_vid')).toBe(id)
  })
})
