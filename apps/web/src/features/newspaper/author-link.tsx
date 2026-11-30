import type { ReactNode } from 'react'
import { PressLink } from './controls'
import { authorPath, clippingPath } from './model'

type Destination =
  | { section: 'author'; author: string; cursor?: string }
  | { section: 'staff'; cursor?: string }
  | { section: 'article'; clipping: string; edition?: string }
export type ReaderContext = { universe: string; publicReader?: boolean }
export function ReaderLink({
  universe,
  publicReader,
  to,
  children,
  className,
}: ReaderContext & {
  to: Destination
  children: ReactNode
  className?: string
}) {
  if (!publicReader)
    return (
      <PressLink className={className} search={to}>
        {children}
      </PressLink>
    )
  const path =
    to.section === 'article'
      ? clippingPath(universe, to.clipping)
      : to.section === 'author'
        ? authorPath(universe, to.author, to.cursor)
        : '/newspaper/' +
          encodeURIComponent(universe) +
          '/authors' +
          (to.cursor ? '?' + new URLSearchParams({ before: to.cursor }) : '')
  return (
    <a className={className} href={path}>
      {children}
    </a>
  )
}
