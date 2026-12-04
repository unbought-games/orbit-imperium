import { PlayerKinds } from './player-name'
import { useEffect, useState } from 'react'
import { createStore } from 'zustand/vanilla'
import { useStore } from 'zustand'
import { readSharedReport, type SharedReport } from '../adapters/report-sharing'
import { ReportObservation } from './report-observation'
import { Button } from '../ui/button'
import { Heading, Text } from '../ui/typography'
import styles from './report-sharing.module.css'
export function SharedReportPage({
  token,
  initial,
}: {
  token: string
  initial?: SharedReport | null
}) {
  const [store] = useState(() =>
    createStore<{ report: SharedReport | null }>(() => ({
      report: initial ?? null,
    })),
  )
  const report = useStore(store, (s) => s.report)
  const [error, setError] = useState(
    initial === null ? 'This public link is unavailable.' : '',
  )
  const [retry, setRetry] = useState(0)
  useEffect(() => {
    if (retry === 0 && initial !== undefined) return
    const controller = new AbortController()
    store.setState({ report: null })
    setError('')
    void readSharedReport(token, controller.signal)
      .then((report) => {
        if (!controller.signal.aborted) store.setState({ report })
      })
      .catch((error: unknown) => {
        if (!controller.signal.aborted)
          setError(
            error instanceof Error ? error.message : 'Report unavailable.',
          )
      })
    return () => controller.abort()
  }, [store, token, retry, initial])
  return (
    <main id="main-content" className={styles.publicPage}>
      <a href="/" className={styles.brand}>
        Orbit Imperium
      </a>
      <Heading level={1}>Shared report</Heading>
      {error ? (
        <>
          <Text role="alert">{error}</Text>
          <Button onClick={() => setRetry((n) => n + 1)}>Retry</Button>
        </>
      ) : report ? (
        <PublishedReport report={report} />
      ) : (
        <Text role="status">Loading shared report…</Text>
      )}
    </main>
  )
}

export function PublishedReport({ report }: { report: SharedReport }) {
  return (
    <>
      <Text>
        Observed{' '}
        <time dateTime={new Date(report.observed_at).toISOString()}>
          {new Date(report.observed_at).toLocaleString()}
        </time>
      </Text>
      <Text>
        “Your” refers to the player who shared this observation.{' '}
        {!report.options.include_identity && 'Player and planet names hidden. '}
        {!report.options.include_coordinates && 'Coordinates hidden.'}
      </Text>
      <PlayerKinds.Provider value={report.player_kinds ?? {}}>
        <ReportObservation
          payload={report.payload}
          playerNames={report.player_names}
          playerAlliances={report.player_alliances}
          shared
        />
      </PlayerKinds.Provider>
    </>
  )
}
