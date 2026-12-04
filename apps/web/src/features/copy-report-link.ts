/** The visible input stays inside the modal, so focus and selection are usable
 * even when clipboard permissions or the async Clipboard API are unavailable.
 */
export async function copyReportLink(input: HTMLInputElement) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(input.value)
      return true
    }
  } catch {
    /* Try the selected-input fallback below. */
  }
  if (!input.isConnected) return false
  input.focus({ preventScroll: true })
  input.select()
  input.setSelectionRange(0, input.value.length)
  try {
    return document.execCommand('copy')
  } catch {
    return false
  }
}

/** Start the clipboard write during the gesture. Some browsers require that
 * activation even though the public URL is only known after the server replies.
 */
export async function copyPendingReportLink(url: Promise<string | undefined>) {
  if (!navigator.clipboard?.write || typeof ClipboardItem === 'undefined')
    return false
  const contents = url.then((value) => {
    if (!value) throw new Error('No confirmed public link')
    return new Blob([value], { type: 'text/plain' })
  })
  // A browser may reject the write before it consumes the promised blob.
  void contents.catch(() => {})
  try {
    await navigator.clipboard.write([
      new ClipboardItem({ 'text/plain': contents }),
    ])
    return true
  } catch {
    return false
  }
}
