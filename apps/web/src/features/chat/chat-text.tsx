import { Fragment, useEffect, useState } from 'react'
import type { Coordinator } from '../../client-model/coordinator'
import { useGameSession } from '../../shell/session-context'
import { CoordinateLink } from '../coordinate-link'
import { readSharedReport } from '../../adapters/report-sharing'
import { readPublicAlliance } from '../../adapters/alliances'
import { ReportShareControl } from '../report-share-control'
import {
  chatTokens,
  flattenChat,
  sharedReportLabel,
  snippetText,
} from './chat-links'

function PublishedLink({
  id,
  url,
  allianceUniverse,
}: {
  id: string
  url: string
  allianceUniverse?: string
}) {
  const fallback = allianceUniverse ? 'Alliance profile' : 'Shared report'
  const [label, setLabel] = useState(fallback)
  useEffect(() => {
    const abort = new AbortController()
    const label = allianceUniverse
      ? readPublicAlliance(allianceUniverse, id, abort.signal).then(
          (r) => r.summary.name,
        )
      : readSharedReport(id, abort.signal).then(sharedReportLabel)
    void label
      .then((name) => {
        if (!abort.signal.aborted) setLabel(name)
      })
      .catch(() => {
        if (!abort.signal.aborted) setLabel(fallback)
      })
    return () => abort.abort()
  }, [id, allianceUniverse, fallback])
  return (
    <a href={url} target="_blank" rel="noreferrer">
      {label}
    </a>
  )
}
function renderTokens(tokens: ReturnType<typeof chatTokens>): React.ReactNode {
  return tokens.map((t, i) => {
    if (t.type === 'coordinate')
      return <CoordinateLink inline key={i} at={t.at} target={t.target} />
    if (t.type === 'shared' || t.type === 'alliance')
      return (
        <PublishedLink
          key={t.url + i}
          url={t.url}
          id={t.id}
          allianceUniverse={
            t.type === 'alliance'
              ? new URL(t.url).pathname.split('/')[2]
              : undefined
          }
        />
      )
    if (t.type === 'private' || t.type === 'link')
      return (
        <a key={i} href={t.url} target="_blank" rel="noreferrer">
          {t.label}
        </a>
      )
    if (t.type === 'bold')
      return <strong key={i}>{renderTokens(t.children)}</strong>
    if (t.type === 'italic') return <em key={i}>{renderTokens(t.children)}</em>
    return <Fragment key={i}>{'text' in t && t.text}</Fragment>
  })
}
export function ChatText({ text }: { text: string }) {
  const { universeName: universe, view } = useGameSession()
  return (
    <>
      {renderTokens(
        chatTokens(
          text,
          window.location.origin,
          universe,
          view.binding.universe,
        ),
      )}
    </>
  )
}
export function chatSnippet(
  text: string,
  universe: string,
  universeId?: string,
) {
  return snippetText(
    chatTokens(text, window.location.origin, universe, universeId),
  )
}
export function ChatDraftLinkHint({
  text,
  model,
  setDraft,
}: {
  text: string
  model: Coordinator
  setDraft: (s: string) => void
}) {
  const { universeName: universe, view } = useGameSession()
  const link = flattenChat(
    chatTokens(text, window.location.origin, universe, view.binding.universe),
  ).find((t) => t.type === 'private')
  if (!link || !('id' in link)) return null
  return (
    <div>
      Only you can open this report.{' '}
      <ReportShareControl
        model={model}
        report={link.id}
        onUseLink={(url) => setDraft(text.replace(link.url, url))}
      />
    </div>
  )
}
