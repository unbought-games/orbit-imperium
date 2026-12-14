import { catalog, item } from './library'

const list = new Intl.ListFormat('en')
const resources = ['metal', 'crystal', 'deuterium']

// Answer cost and unlock queries from the same snapshot as Facts.astro.
export function catalogSummary({
  title,
  base,
  entry,
  summary,
}: (typeof catalog)[number]) {
  const leveled = ['Building', 'Research'].includes(entry.key.kind)
  const costs = base.flatMap((amount, i) =>
    amount ? [amount.toLocaleString('en-US') + ' ' + resources[i]] : [],
  )
  if (!costs.length)
    return (
      entry.technical_data?.facts.find((f) => f.label === 'Power requirement')
        ?.value ?? summary
    )
  const requirements = entry.requirements.map(
    (r) => item(r.building ?? r.research).title + ' ' + r.level,
  )
  const unlock = requirements.length
    ? 'Requires ' + list.format(requirements) + '.'
    : 'No prerequisites.'
  return (
    (leveled ? title + ' level 1' : title) +
    ' costs ' +
    list.format(costs) +
    '. ' +
    unlock
  )
}
