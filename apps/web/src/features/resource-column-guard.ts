// A larger jump can cross both fit thresholds at once. If columns collapse
// again within a second, stay in rows until width-affecting updates settle.
export function resourceColumnGuard(inRows: () => boolean, fit: () => void) {
  let lastRestore = -Infinity
  let pending: ReturnType<typeof setTimeout> | undefined

  function check() {
    pending = undefined
    const restoring = inRows()
    fit()
    if (restoring && !inRows()) lastRestore = performance.now()
  }

  return {
    update() {
      if (
        pending !== undefined ||
        (inRows() && performance.now() - lastRestore < 1000)
      ) {
        clearTimeout(pending)
        pending = setTimeout(check, 500)
      } else {
        check()
      }
    },
    dispose() {
      clearTimeout(pending)
    },
  }
}
