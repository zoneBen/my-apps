const HTML_ESCAPES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
}

export function escapeHtml(input: string): string {
  return input.replace(/[&<>"']/g, (char) => HTML_ESCAPES[char]!)
}

function renderInline(escaped: string): string {
  return escaped
    .replace(/`([^`\n]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*\n]+)\*/g, '<em>$1</em>')
    .replace(
      /\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/g,
      '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>',
    )
}

/**
 * Safe subset Markdown renderer: all raw HTML is escaped before inline
 * formatting, so the returned string never contains untrusted tags or
 * javascript: links. Supports headings (# to ###), paragraphs, bold/italic,
 * inline code, fenced code blocks, links and flat ordered/unordered lists.
 */
export function renderMarkdown(source: string): string {
  const lines = source.replace(/\r\n?/g, '\n').split('\n')
  const html: string[] = []
  let paragraph: string[] = []
  let listType: 'ul' | 'ol' | null = null
  let index = 0

  const flushParagraph = (): void => {
    if (!paragraph.length) return
    html.push(`<p>${paragraph.map(renderInline).join('<br>')}</p>`)
    paragraph = []
  }

  const closeList = (): void => {
    if (!listType) return
    html.push(`</${listType}>`)
    listType = null
  }

  while (index < lines.length) {
    const raw = lines[index] ?? ''
    const trimmed = raw.trim()

    if (/^```/.test(trimmed)) {
      flushParagraph()
      closeList()
      const code: string[] = []
      index += 1
      while (index < lines.length && !/^```/.test((lines[index] ?? '').trim())) {
        code.push(escapeHtml(lines[index] ?? ''))
        index += 1
      }
      index += 1
      html.push(`<pre><code>${code.join('\n')}</code></pre>`)
      continue
    }

    if (!trimmed) {
      flushParagraph()
      closeList()
      index += 1
      continue
    }

    const heading = /^(#{1,3})\s+(.+)$/.exec(trimmed)
    if (heading) {
      flushParagraph()
      closeList()
      // Demote headings so embedded Markdown never emits a second page-level <h1>.
      const level = heading[1]!.length + 1
      html.push(`<h${level}>${renderInline(escapeHtml(heading[2]!))}</h${level}>`)
      index += 1
      continue
    }

    const unordered = /^[-*]\s+(.+)$/.exec(trimmed)
    const ordered = /^\d+\.\s+(.+)$/.exec(trimmed)
    if (unordered || ordered) {
      const desired: 'ul' | 'ol' = unordered ? 'ul' : 'ol'
      const itemText = (unordered ?? ordered)![1]!
      flushParagraph()
      if (listType !== desired) {
        closeList()
        listType = desired
        html.push(`<${desired}>`)
      }
      html.push(`<li>${renderInline(escapeHtml(itemText))}</li>`)
      index += 1
      continue
    }

    closeList()
    paragraph.push(escapeHtml(trimmed))
    index += 1
  }

  flushParagraph()
  closeList()
  return html.join('\n')
}
