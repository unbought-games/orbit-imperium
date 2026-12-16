// Exact names and player shorthand should outrank approximate body matches.
export function normalize(value) {
  return value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
}

export function matchTitles(index, query) {
  const terms = query.split(' ')
  const exact = [],
    prefix = []
  let expanded = query,
    matched = 0
  for (const [url, title, aliases] of index) {
    const labels = [title, ...aliases].map(normalize)
    if (labels.includes(query)) exact.push([url, title])
    else if (
      terms.every((t) =>
        labels.some((s) => s.split(' ').some((w) => w.startsWith(t))),
      )
    )
      prefix.push([url, title])
    for (const key of labels.slice(1)) {
      if (
        key.length > matched &&
        (query === key || query.startsWith(key + ' '))
      ) {
        matched = key.length
        expanded = labels[0] + query.slice(key.length)
      }
    }
  }
  return { expanded, titles: [...exact, ...prefix] }
}
