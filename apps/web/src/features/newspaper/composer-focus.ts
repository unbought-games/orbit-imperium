// Keep the draft, consent and submit controls together. Phones need extra
// room below them for the floating command orb and bottom navigation.
export function revealComposer(region: HTMLElement | null) {
  const compact = window.matchMedia('(max-width: 1023px)').matches
  region?.scrollIntoView({
    block: compact ? 'center' : 'nearest',
    behavior: 'instant',
  })
}

export function focusComposer(input: HTMLTextAreaElement | null) {
  if (!input) return
  input.focus({ preventScroll: true })
  revealComposer(input.form)
}
