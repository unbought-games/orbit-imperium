import type { ComponentProps } from 'react'
import components from 'fumadocs-ui/mdx'

// Fumapress prefixes content links with Astro's base before calling this
// component. Authors use the deployed paths so raw Markdown works on its own.
function ContentLink({ href, ...props }: ComponentProps<'a'>) {
  const base = import.meta.env.BASE_URL.replace(/\/$/, '')
  const url = href?.startsWith(base + base + '/')
    ? href.slice(base.length)
    : href
  return <a href={url} {...props} />
}

export default { ...components, a: ContentLink }
