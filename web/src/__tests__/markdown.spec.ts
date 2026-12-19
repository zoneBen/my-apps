import { describe, expect, it } from 'vitest'
import { escapeHtml, renderMarkdown } from '../utils/markdown'

describe('markdown utils', () => {
  it('escapes raw HTML and rejects javascript links', () => {
    expect(escapeHtml(`<a href="x">'&</a>`)).toBe('&lt;a href=&quot;x&quot;&gt;&#39;&amp;&lt;/a&gt;')
    const output = renderMarkdown(
      '<img src=x onerror="alert(1)">\n\n[click](javascript:alert(1))',
    )
    expect(output).not.toContain('<img')
    expect(output).not.toContain('<a href')
    expect(output).toContain('&lt;img src=x onerror=&quot;alert(1)&quot;&gt;')
    expect(output).toContain('[click](javascript:alert(1))')
  })

  it('renders headings, paragraphs, inline styles and safe links', () => {
    const output = renderMarkdown(
      '# Title\r\n\r\nHello **bold** and *italic* with `code`.\nSecond line\n\n## Section\n[site](https://example.com/a?b=1)',
    )
    expect(output).toContain('<h2>Title</h2>')
    expect(output).toContain('<h3>Section</h3>')
    expect(output).toContain('<p>Hello <strong>bold</strong> and <em>italic</em> with <code>code</code>.<br>Second line</p>')
    expect(output).toContain(
      '<a href="https://example.com/a?b=1" target="_blank" rel="noopener noreferrer">site</a>',
    )
  })

  it('renders flat lists and switches list types', () => {
    const output = renderMarkdown('- one\n* two\n\n1. first\n2. second')
    expect(output).toContain('<ul>')
    expect(output).toContain('<li>one</li>')
    expect(output).toContain('<li>two</li>')
    expect(output).toContain('</ul>')
    expect(output).toContain('<ol>')
    expect(output).toContain('<li>first</li>')
    expect(output).toContain('<li>second</li>')
    expect(output).toContain('</ol>')
  })

  it('renders fenced code blocks without inline formatting and handles empty input', () => {
    const output = renderMarkdown('```js\nconst x = "<tag>" **raw**\n```\n\n### End')
    expect(output).toContain('<pre><code>const x = &quot;&lt;tag&gt;&quot; **raw**</code></pre>')
    expect(output).not.toContain('<strong>raw</strong>')
    expect(output).toContain('<h4>End</h4>')
    expect(renderMarkdown('')).toBe('')
    expect(renderMarkdown('unterminated\n```\nstill code')).toContain(
      '<pre><code>still code</code></pre>',
    )
  })
})
