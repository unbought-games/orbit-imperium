import { useId, type ComponentProps } from 'react'
import { CatalogCountdown, ImageTile } from '../../ui/image-catalog'
import { VisuallyHidden } from '../../ui/visually-hidden'
import { Hammer, ListPlus, Check, Clock3, AlertTriangle } from 'lucide-react'
import type { ProgressionProps } from './shared'
import type { ProgressionRequest } from './options'
import { useMobileLayout } from '../../ui/use-mobile-layout'
import { ResourceCostPreview } from '../../ui/resource-costs'
import type { components } from '../../contracts'
import { Button } from '../../ui/button'
import { useBuildingQuickBuild } from './use-building-quick-build'
import styles from './building-quick-build.module.css'

export function BuildingQuickBuild({
  model,
  view,
  request,
  tile,
  unavailable,
  cost,
  showDesktopCosts,
  energyDemand,
}: {
  model: ProgressionProps['coordinator']
  view: ProgressionProps['view']
  request: Extract<ProgressionRequest, { type: 'Upgrade' }>
  tile: ComponentProps<typeof ImageTile>
  cost: components['schemas']['Resources'] | null
  showDesktopCosts: boolean
  energyDemand: bigint | null
  unavailable: string
}) {
  const mobile = useMobileLayout()
  const description = useId()
  const title = tile.title
  const { proposal, reason, submit, feedback, recover } = useBuildingQuickBuild(
    {
      model,
      view,
      request,
      unavailable,
    },
  )
  const terms = proposal?.terms?.type === 'Building' ? proposal.terms : null
  const verb = proposal?.queue_position ? 'Queue' : 'Build'
  const ActionIcon = proposal?.queue_position ? ListPlus : Hammer
  return (
    <div>
      <ImageTile
        {...tile}
        compactCaption={mobile}
        summary={
          (energyDemand !== null || (cost && (mobile || showDesktopCosts))) && (
            <ResourceCostPreview cost={cost} energyDemand={energyDemand} />
          )
        }
        action={
          <div
            className={styles.action}
            role="group"
            aria-label={`${title} quick build`}
            data-phase={feedback.phase}
          >
            <span
              className={styles.layer}
              aria-hidden={feedback.phase !== 'hammer'}
            >
              <Button
                type="button"
                size="small"
                className={styles.build}
                padding="compact"
                variant="ghost"
                aria-label={`${verb} ${title}${terms ? ` level ${terms.target_level}` : ''}`}
                aria-describedby={description}
                title={
                  reason || `${verb} ${title} level ${terms?.target_level}`
                }
                disabled={!!reason || feedback.phase !== 'hammer'}
                onClick={submit}
              >
                <ActionIcon size={16} aria-hidden="true" />
              </Button>
            </span>
            <span
              className={`${styles.layer} ${styles.check}`}
              aria-hidden={feedback.phase !== 'check'}
              aria-label={feedback.status}
              title={feedback.status}
              role="img"
            >
              <Check size={20} aria-hidden="true" />
            </span>
            <span
              className={styles.layer}
              aria-hidden={feedback.phase !== 'pending'}
              aria-label={feedback.status}
              title={feedback.status}
              role="img"
            >
              <Clock3 size={16} aria-hidden="true" />
            </span>
            <CatalogCountdown
              className={`${styles.layer} ${styles.countdown}`}
              aria-hidden={feedback.phase !== 'countdown'}
              aria-label={`${title} time remaining`}
            >
              {feedback.work?.secondsRemaining != null
                ? feedback.work.countdown
                : ''}
            </CatalogCountdown>
            <span
              className={styles.layer}
              aria-hidden={feedback.phase !== 'uncertain'}
            >
              <Button
                variant="ghost"
                className={styles.build}
                disabled={feedback.phase !== 'uncertain'}
                onClick={recover}
                aria-label={`Check ${title} build status`}
                title={feedback.status}
              >
                <AlertTriangle size={18} aria-hidden="true" />
              </Button>
            </span>
            <VisuallyHidden id={description}>
              {reason ||
                (proposal?.queue_position
                  ? 'Queue the next level. Resources are charged at start.'
                  : 'Build the next level on this planet.')}
            </VisuallyHidden>
          </div>
        }
      />
    </div>
  )
}
