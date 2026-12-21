import { Timestamp } from '../../ui/timestamp'
import { resourceNames } from '../../client-model/resources'
import { ResourceValue } from '../../ui/resource-value'
import { formatWholeNumber } from '../../ui/whole-number'
import { cutoff, has, type Stock } from './model'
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
      <span>
        Last docking <Timestamp value={cutoff} defaultView="local" />
      </span>
      <span>
        Final shift <Timestamp value={cutoff + 10800000} defaultView="local" />
      </span>
      <span>
        Launch <Timestamp value={cutoff + 18000000} defaultView="local" />
      </span>
    </div>
  )
}
