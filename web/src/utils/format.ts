function trimTrailingZero(value: string): string {
  return value.endsWith('.0') ? value.slice(0, -2) : value
}

export function formatCount(value: number): string {
  if (!Number.isFinite(value) || value < 0) return '0'
  if (value < 1_000) return String(Math.trunc(value))
  if (value < 1_000_000) return `${trimTrailingZero((value / 1_000).toFixed(1))}k`
  if (value < 1_000_000_000) return `${trimTrailingZero((value / 1_000_000).toFixed(1))}M`
  return `${trimTrailingZero((value / 1_000_000_000).toFixed(1))}B`
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B'
  if (bytes < 1024) return `${Math.trunc(bytes)} B`
  const units = ['KiB', 'MiB', 'GiB', 'TiB']
  let value = bytes
  let unitIndex = -1
  do {
    value /= 1024
    unitIndex += 1
  } while (value >= 1024 && unitIndex < units.length - 1)
  return `${value.toFixed(1)} ${units[unitIndex]}`
}

export function formatDate(ms: number | null | undefined, locale = 'zh-CN'): string {
  if (ms === null || ms === undefined) return '—'
  const date = new Date(ms)
  if (Number.isNaN(date.getTime())) return '—'
  return new Intl.DateTimeFormat(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).format(date)
}

export function formatDateTime(ms: number | null | undefined, locale = 'zh-CN'): string {
  if (ms === null || ms === undefined) return '—'
  const date = new Date(ms)
  if (Number.isNaN(date.getTime())) return '—'
  return new Intl.DateTimeFormat(locale, {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  }).format(date)
}
