import { expect, it } from 'vitest'
import { allianceMarkdown, markdownPreview } from './markdown'
it('renders basic formatting while disabling HTML images embeds and unsafe protocols', () => {
  const html = allianceMarkdown(
    '**Welcome**\n\n[Safe](https://example.com) [Bad](javascript:alert(1)) [Data](data:text/html,test) [Relative](//evil.example)\n\n![Image](https://example.com/x.png)\n\n<iframe src="https://example.com"></iframe><script>alert(1)</script>',
  )
  expect(html).toContain('<strong>Welcome</strong>')
  expect(html).toContain('href="https://example.com"')
  expect(html).not.toMatch(/<(img|iframe|script)\b/)
  expect(html).not.toMatch(/href="(javascript:|data:|\/\/)/)
})

it('automatically links ordinary URLs and isolates external destinations', () => {
  const html = allianceMarkdown(
    'Meet us at https://discord.com/invite/example or [apply](https://example.com/apply).',
  )
  expect(html).toContain('href="https://discord.com/invite/example"')
  expect(html).toContain('rel="noopener noreferrer"')
  expect(html).toContain('target="_blank"')
})

it('summarizes formatted messages as one line of readable text', () => {
  expect(
    markdownPreview(
      '**Convoy** update\n\n- Meet at [Forge](/forge)\n- Bring `cargo`',
    ),
  ).toBe('Convoy update Meet at Forge Bring cargo')
})
