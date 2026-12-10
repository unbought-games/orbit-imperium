import { useContext } from 'react'
import type { components } from '../../contracts'
import { SessionContext } from '../../shell/session-context'
import { catalogPage } from '../../shell/catalog-routes'
import { routeTarget } from '../../shell/route-target'
import { bodyName, coordinates, label } from '../../ui/format'
import { Heading, Text } from '../../ui/typography'
import { Section } from '../../ui/section'
import { Link } from '../../ui/link'
import { ErrorDetails } from '../../ui/error-details'

type Notice = components['schemas']['DevelopmentQueueClearedPayload4']
const reasons: Partial<Record<Notice['reason'], string>> = {
  InsufficientResources:
    'The colony had too few resources. Supply it before ordering again.',
  LabLocked:
    'The research lab was busy. Wait for the conflicting work to finish before ordering again.',
  YardLocked:
    'The shipyard was busy. Wait for the conflicting work to finish before ordering again.',
  NoFreeField:
    'The colony had no free fields. Make room before ordering again.',
  EnergyRequired:
    'The colony needed more energy. Increase its supply before ordering again.',
  PrerequisiteMissing:
    'A required building or technology was missing. Review the requirements before ordering again.',
}

export function DevelopmentQueueReport({ notice }: { notice: Notice }) {
  const session = useContext(SessionContext)
  const host = session?.view.bodies.find((body) => body.id === notice.body)
  const diagnostic = [
    'development.queue.start',
    `Build: ${import.meta.env.ORBIT_CLIENT_BUILD || 'development'}`,
    `Order: ${notice.item.kind} / ${notice.item.id} / level ${notice.target_level}`,
    `Body: ${notice.body}`,
    `Condition: ${notice.reason}`,
    `Waiting orders cleared: ${notice.cleared}`,
  ].join('\n')
  return (
    <Section>
      <Heading level={2}>
        {label(notice.item.id)} level {notice.target_level} could not start
      </Heading>
      <Text>
        {host ? `${bodyName(host)} ${coordinates(host)}` : 'Former colony'}
      </Text>
      <Text>
        {host
          ? (reasons[notice.reason] ??
            'Review the current requirements in Develop before ordering again.')
          : 'This location is no longer in your empire. Choose an owned colony for a new order.'}
      </Text>
      <Text>
        {notice.cleared === 1
          ? 'One waiting order was cleared.'
          : `All ${notice.cleared} waiting orders were cleared.`}{' '}
        No resources were charged.
      </Text>
      {host && session && (
        <Link
          {...routeTarget(
            session.universeName,
            catalogPage(notice.item),
            host.id,
            notice.item.id,
          )}
        >
          Review {label(notice.item.id)}
        </Link>
      )}
      <ErrorDetails report={diagnostic} />
    </Section>
  )
}
