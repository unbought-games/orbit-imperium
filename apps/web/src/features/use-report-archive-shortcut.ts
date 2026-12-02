import { useEffect, useRef } from 'react'

/** Activate the existing archive control so keyboard and pointer rules agree. */
function useArchiveShortcut<T extends HTMLElement>(
  enabled: boolean,
  resolveButton: (scope: T) => HTMLButtonElement | null,
) {
  const scope = useRef<T>(null)
  useEffect(() => {
    if (!enabled) return
    function archive(event: KeyboardEvent) {
      if (
        event.key.toLowerCase() !== 'e' ||
        event.defaultPrevented ||
        event.repeat ||
        event.isComposing ||
        event.altKey ||
        event.ctrlKey ||
        event.metaKey ||
        event.shiftKey ||
        !scope.current
      )
        return
      const button = resolveButton(scope.current)
      if (!button || button.disabled) return
      const target = event.target
      if (
        target instanceof HTMLElement &&
        (target.isContentEditable ||
          target.closest(
            'input:not([type="checkbox"]):not([type="radio"]), textarea, select, [role="textbox"], [role="combobox"], dialog[open], [role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]',
          ))
      )
        return
      // Modal surfaces own all input; nonmodal overlays only own their focus.
      if (
        [...document.querySelectorAll(':modal, [aria-modal="true"]')].some(
          (overlay) => overlay.getClientRects().length > 0,
        )
      )
        return
      event.preventDefault()
      button.click()
    }
    window.addEventListener('keydown', archive)
    return () => window.removeEventListener('keydown', archive)
  }, [enabled, resolveButton])
  return scope
}

const directButton = (button: HTMLButtonElement) => button

export function useReportArchiveShortcut(enabled: boolean) {
  return useArchiveShortcut(enabled, directButton)
}

function hoveredArchiveButton(list: HTMLDivElement) {
  return list.querySelector<HTMLButtonElement>(
    'article:hover button[aria-keyshortcuts="e"]',
  )
}

export function useHoveredReportArchiveShortcut(enabled: boolean) {
  return useArchiveShortcut(enabled, hoveredArchiveButton)
}
