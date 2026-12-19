function pad(value: number): string {
  return String(value).padStart(2, '0')
}

/** Convert unix millis to `<input type="datetime-local">` value in local time. */
export function toLocalDateTimeInput(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return ''
  const date = new Date(ms)
  if (Number.isNaN(date.getTime())) return ''
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`
}

/** Parse a local datetime input value back to unix millis (or null when empty). */
export function fromLocalDateTimeInput(value: string): number | null {
  const trimmed = value.trim()
  if (!trimmed) return null
  const date = new Date(trimmed)
  if (Number.isNaN(date.getTime())) return null
  return date.getTime()
}
