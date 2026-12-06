import { defineConfig } from 'astro/config'
import tailwindcss from '@tailwindcss/vite'
import press from '@fumapress/astro'

export default defineConfig({
  base: '/docs',
  outDir: '../web/dist/docs',
  trailingSlash: 'always',
  devToolbar: { enabled: false },
  integrations: [
    press({
      components: './src/markdown-components.tsx',
      collections: { docs: { dir: 'content' } },
      includeProcessedMarkdown: true,
    }),
  ],
  vite: {
    plugins: [tailwindcss()],
    build: { license: { fileName: 'third-party.txt' } },
  },
})
