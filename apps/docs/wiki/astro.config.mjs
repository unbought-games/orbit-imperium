import { defineConfig } from 'astro/config'
import react from '@astrojs/react'

export default defineConfig({
  base: '/wiki',
  outDir: '../../web/dist/wiki',
  trailingSlash: 'always',
  devToolbar: { enabled: false },
  integrations: [react()],
  vite: { build: { license: { fileName: 'third-party.txt' } } },
})
