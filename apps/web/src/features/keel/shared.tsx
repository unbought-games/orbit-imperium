import { resourceNames } from '../../client-model/resources'
import { ResourceValue } from '../../ui/resource-value'
import { formatWholeNumber } from '../../ui/whole-number'
import { has, type Stock } from './model'
import styles from './yard.module.css'
export function Amounts({
  value,
  all = false,
}: {
  value: Stock
  all?: boolean
}) {
  if (!all && !has(value)) return <>None</>
  return (
    <span className={styles.amounts}>
      {resourceNames.map((k) =>
        all || value[k] ? (
          <ResourceValue key={k} resource={k}>
            {formatWholeNumber(String(value[k] ?? 0))}
          </ResourceValue>
        ) : null,
      )}
    </span>
  )
}
export function Deadlines() {
  return (
    <div className={styles.dates}>
      Jan 3, 2027 UTC · Dock by 15:00 · Last shift&nbsp;18:00 ·
      Launch&nbsp;20:00
    </div>
  )
}
