/** Apply a range in display order, retaining selections outside that range. */
export function toggleReportSelection(
  selected: ReadonlySet<string>,
  visible: string[],
  id: string,
  checked: boolean,
  anchor: string | null,
) {
  const next = new Set(selected)
  const start = anchor === null ? -1 : visible.indexOf(anchor)
  const end = visible.indexOf(id)
  const range =
    start < 0 || end < 0
      ? [id]
      : visible.slice(Math.min(start, end), Math.max(start, end) + 1)
  for (const report of range) {
    if (checked) next.add(report)
    else next.delete(report)
  }
  return next
}
