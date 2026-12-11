import { PublicAllianceError } from './war-error'
import { AllianceHonors } from '../rewards/recognition'
import { rememberInvitation } from '../../client-model/community-invitation'
import { invitationEntryPath } from '../../client-model/invitation-entry'
import { useEffect } from 'react'
import { LoadingRegion } from '../../ui/loading-region'
import { recruitmentEntryPath } from '../../client-model/recruitment'
import { usePublicAlliance } from '../../client-model/use-public-alliance'
import { ButtonLinkAnchor } from '../../ui/button'
import { PublicAllianceTemplate } from './public-template'
import styles from './presentation.module.css'
export function PublicAlliancePage({
  universe,
  alliance,
  invitation,
}: {
  universe: string
  alliance?: string
  invitation?: string
}) {
  const publicAlliance = usePublicAlliance(universe, alliance, invitation)
  const { data, error } = publicAlliance
  useEffect(() => {
    const code = new URLSearchParams(location.search).get('rewards_invitation')
    if (code && data?.summary.id) {
      try {
        rememberInvitation(localStorage, code)
      } catch {
        /* Optional local recall; acceptance is still explicit. */
      }
    }
  }, [data?.summary.id])
  useEffect(() => {
    document.title = `${data?.summary.name ?? 'Alliance'} · Orbit Imperium`
  }, [data?.summary.name])
  const destination = data
    ? recruitmentEntryPath({ universe, alliance: data.summary.id, invitation })
    : ''
  const rewardCode = new URLSearchParams(location.search).get(
    'rewards_invitation',
  )
  const signinHref =
    (rewardCode && invitationEntryPath(rewardCode, location.pathname)) ||
    `/login?${new URLSearchParams({ redirect: destination })}`
  return (
    <main id="main">
      <LoadingRegion loading={!data && !error} label="Loading alliance…">
        {data ? (
          <PublicAllianceTemplate
            data={data}
            honors={<AllianceHonors alliance={data.summary.id} />}
            signinHref={signinHref}
            action={
              error ? (
                <PublicAllianceError result={publicAlliance} />
              ) : (
                <ButtonLinkAnchor href={signinHref}>
                  {data.summary.recruitment === 'Open'
                    ? `Join ${data.summary.name}`
                    : data.summary.recruitment === 'Application'
                      ? `Apply to ${data.summary.name}`
                      : 'Start your empire'}{' '}
                  <span aria-hidden="true">→</span>
                </ButtonLinkAnchor>
              )
            }
          />
        ) : error ? (
          <div className={styles.loading}>
            <a href="/">Orbit Imperium</a>
            <h1>Alliance unavailable</h1>
            <PublicAllianceError result={publicAlliance} label="Retry" />
            <p>
              <a href={`/alliances/${universe}`}>Explore other alliances</a>
            </p>
          </div>
        ) : null}
      </LoadingRegion>
    </main>
  )
}
