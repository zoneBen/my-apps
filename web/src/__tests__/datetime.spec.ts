import { describe, expect, it } from 'vitest'
import { fromLocalDateTimeInput, toLocalDateTimeInput } from '../utils/datetime'

describe('datetime helpers', () => {
  it('round-trips datetime-local input values', () => {
    const ms = new Date(2026, 11, 19, 8, 5, 0).getTime()
    const text = toLocalDateTimeInput(ms)
    expect(text).toBe('2026-12-19T08:05')
    expect(fromLocalDateTimeInput(text)).toBe(ms)
  })

  it('handles empty, null and invalid values', () => {
    expect(toLocalDateTimeInput(null)).toBe('')
    expect(toLocalDateTimeInput(undefined)).toBe('')
    expect(toLocalDateTimeInput(Number.NaN)).toBe('')
    expect(fromLocalDateTimeInput('')).toBeNull()
    expect(fromLocalDateTimeInput('   ')).toBeNull()
    expect(fromLocalDateTimeInput('not-a-date')).toBeNull()
  })
})
