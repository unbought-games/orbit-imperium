import { getCollection } from 'astro:content'
import { toFumadocsSource } from '@fumadocs/astro/source'
import { createPress, recommendedPreset } from '@fumapress/astro/config'

const source = toFumadocsSource(
  await getCollection('docs'),
  await getCollection('meta'),
)

export default createPress(source).config({
  site: { name: 'Orbit Imperium API' },
  preset: recommendedPreset({
    ogImage: false,
    robots: false,
    rss: false,
    llms: { autoRedirect: false },
  }),
  head: [{ tag: 'link', attrs: { rel: 'icon', href: '/docs/orbit.svg' } }],
  ui: {
    layoutProps: {
      nav: {
        title: (
          <>
            <img src="/docs/orbit.svg" width={28} height={28} alt="" /> Orbit
            Imperium API
          </>
        ),
      },
    },
  },
})
