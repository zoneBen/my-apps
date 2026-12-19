import { describe, expect, it } from 'vitest'
import { formatBytes, formatCount, formatDate, formatDateTime } from '../utils/format'

describe('formatCount', () => {
  it('formats small and large counts', () => {
    expect(formatCount(0)).toBe('0')
    expect(formatCount(999)).toBe('999')
    expect(formatCount(1000)).toBe('1k')
    expect(formatCount(1250)).toBe('1.3k')
    expect(formatCount(2_400_000)).toBe('2.4M')
    expect(formatCount(-5)).toBe('0')
  })
})

describe('formatBytes', () => {
  it('formats bytes using binary units', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(1024)).toBe('1.0 KiB')
    expect(formatBytes(1024 * 1024 * 3.5)).toBe('3.5 MiB')
    expect(formatBytes(-1)).toBe('0 B')
  })
})

describe('formatDate', () => {
  it('returns a dash for missing values and a date otherwise', () => {
    expect(formatDate(null)).toBe('—')
    expect(formatDate(undefined)).toBe('—')
    expect(formatDate(0)).toContain('1970')
    expect(formatDateTime(null)).toBe('—')
    expect(formatDateTime(0)).toContain('1970')
  })
})
