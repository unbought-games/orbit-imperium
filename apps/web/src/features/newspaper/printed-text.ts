import MarkdownIt from 'markdown-it'
import type Token from 'markdown-it/lib/token.mjs'

export const markdown = new MarkdownIt('commonmark', { html: false })

export function printedText(
  copy: string,
  format: 'inline' | 'body' = 'inline',
) {
  function plain(token: Token): string {
    if (token.children) return token.children.map(plain).join('')
    if (token.block || token.type.endsWith('break'))
      return ' ' + token.content + ' '
    return token.content
  }
  const tokens =
    format === 'inline'
      ? markdown.parseInline(copy, {})
      : markdown.parse(copy, {})
  return tokens.map(plain).join('').replace(/\s+/g, ' ').trim()
}
