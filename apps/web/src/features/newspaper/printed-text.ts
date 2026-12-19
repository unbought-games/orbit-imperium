import MarkdownIt from 'markdown-it'
import type Token from 'markdown-it/lib/token.mjs'

export const markdown = new MarkdownIt('commonmark', { html: false })

export function printedText(copy: string) {
  function plain(token: Token): string {
    if (token.children) return token.children.map(plain).join('')
    if (token.block || token.type.endsWith('break'))
      return ' ' + token.content + ' '
    return token.content
  }
  return markdown
    .parse(copy, {})
    .map(plain)
    .join('')
    .replace(/\s+/g, ' ')
    .trim()
}
