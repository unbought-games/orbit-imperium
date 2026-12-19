import { markdown } from './printed-text'
import type Token from 'markdown-it/lib/token.mjs'
import { createElement, type ReactNode } from 'react'
import { PrintedPlayerName } from '../player-name'
import type { Clipping } from './model'
import styles from './newspaper.module.css'

type Mentions = NonNullable<Clipping['mentions']>

// Build React children from the parser's vocabulary. Never forward authored
// HTML, arbitrary attributes, image requests or nested links to the browser.
function renderCopy(tokens: Token[], mentions: Mentions, links: boolean) {
  const players = new Map(mentions.map((m) => [m.name, m]))
  const seen = new Set<string>()
  function render(stream: Token[], allowLinks: boolean): ReactNode[] {
    let index = 0
    function children(linkable: boolean): ReactNode[] {
      const nodes: ReactNode[] = []
      while (index < stream.length) {
        const key = index++
        const token = stream[key]
        const { type, content, tag, nesting } = token
        if (nesting === -1) break
        if (nesting === 1) {
          const inner = children(linkable && tag !== 'a')
          if (tag === 'a') {
            const href = token.attrGet('href') ?? ''
            nodes.push(
              linkable && /^https?:\/\//i.test(href) ? (
                <a key={key} href={href} rel="noreferrer">
                  {inner}
                </a>
              ) : (
                inner
              ),
            )
          } else if (token.hidden) nodes.push(inner)
          else if (type === 'heading_open')
            nodes.push(<h3 key={key}>{inner}</h3>)
          else if (tag === 'ol')
            nodes.push(
              <ol key={key} start={Number(token.attrGet('start') ?? 1)}>
                {inner}
              </ol>,
            )
          else if (
            ['p', 'strong', 'em', 'blockquote', 'li', 'ul'].includes(tag)
          )
            nodes.push(createElement(tag, { key }, inner))
          else nodes.push(inner)
        } else if (type === 'code_inline') {
          const match = linkable && players.get(content)
          if (!match) nodes.push(content)
          else if (seen.has(match.player)) {
            nodes.push(
              <span key={key} className={styles.repeatName}>
                {content}
              </span>,
            )
          } else {
            seen.add(match.player)
            nodes.push(
              <PrintedPlayerName
                key={key}
                name={content}
                player={match.player}
                insignia={match.insignia}
                className={styles.mention}
              />,
            )
          }
        } else if (type === 'inline' || type === 'image') {
          nodes.push(
            render(token.children ?? [], linkable && type === 'inline'),
          )
        } else if (type === 'softbreak' || type === 'hardbreak') {
          // Earlier editions used a single newline between lines of copy.
          nodes.push(<br key={key} />)
        } else if (type === 'hr') nodes.push(<hr key={key} />)
        else if (type === 'code_block' || type === 'fence')
          nodes.push(
            <pre key={key}>
              <code>{content}</code>
            </pre>,
          )
        else nodes.push(content)
      }
      return nodes
    }
    return children(allowLinks)
  }
  return render(tokens, links)
}

export function ArticleCopy({
  body,
  mentions = [],
}: {
  body: string
  mentions?: Mentions
}) {
  return (
    <div className={styles.copy}>
      {renderCopy(markdown.parse(body, {}), mentions, true)}
    </div>
  )
}

// Headlines, decks and captions often already sit inside a link.
export function InlineCopy({ children }: { children: string }) {
  return <>{renderCopy(markdown.parseInline(children, {}), [], false)}</>
}
