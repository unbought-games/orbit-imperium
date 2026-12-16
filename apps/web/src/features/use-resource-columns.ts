import { useLayoutEffect, useRef } from 'react'
import { resourceColumnGuard } from './resource-column-guard'

function columnsOverflow(panel: HTMLElement) {
  const last = panel.lastElementChild
  return (
    !!last &&
    last.getBoundingClientRect().right > panel.getBoundingClientRect().right
  )
}

function fitColumns(panel: HTMLElement) {
  const rows = panel.hasAttribute('data-rows')
  if (!rows && !columnsOverflow(panel)) return

  // Check intrinsic widths, not the fractional edge of a stretched track.
  // Trying columns in the live grid briefly collapses its rows. Even a
  // synchronous layout read lets the browser adjust the player's scroll anchor.
  const probe = panel.cloneNode(true) as HTMLElement
  probe.removeAttribute('data-rows')
  probe.setAttribute('data-measure-columns', rows ? 'restore' : 'fit')
  probe.inert = true
  probe.style.width = `${panel.getBoundingClientRect().width}px`
  panel.after(probe)
  try {
    panel.toggleAttribute('data-rows', columnsOverflow(probe))
  } finally {
    probe.remove()
  }
}

// The panels use tabular digits. A balance tick only needs a new measurement
// when the number's width can change (or when labels or structure change).
function affectsWidth(record: MutationRecord) {
  return (
    record.type !== 'characterData' ||
    record.oldValue?.replace(/\d/g, '0') !==
      record.target.nodeValue?.replace(/\d/g, '0')
  )
}

export function useResourceColumns<T extends HTMLElement>() {
  const ref = useRef<T>(null)
  useLayoutEffect(() => {
    const panel = ref.current
    if (!panel) return
    let lastWidth: number
    const inRows = () => panel.hasAttribute('data-rows')
    const guard = resourceColumnGuard(inRows, () => fitColumns(panel))
    const fit = () => {
      lastWidth = panel.getBoundingClientRect().width
      guard.update()
    }

    fit()
    let reobserve: number | undefined
    const size = new ResizeObserver(() => {
      if (panel.getBoundingClientRect().width === lastWidth) return
      const rows = inRows()
      fit()
      // A switch changes height inside this delivery. Resume next frame so
      // the observer doesn't trigger a resize loop on its own layout change.
      if (rows !== inRows()) {
        size.disconnect()
        reobserve = requestAnimationFrame(() => size.observe(panel))
      }
    })
    size.observe(panel)
    const content = new MutationObserver((records) => {
      if (records.some(affectsWidth)) fit()
    })
    content.observe(panel, {
      childList: true,
      characterDataOldValue: true,
      subtree: true,
    })
    document.fonts.addEventListener('loadingdone', fit)
    return () => {
      guard.dispose()
      if (reobserve !== undefined) cancelAnimationFrame(reobserve)
      size.disconnect()
      content.disconnect()
      document.fonts.removeEventListener('loadingdone', fit)
    }
  }, [])
  return ref
}
