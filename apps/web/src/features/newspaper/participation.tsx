import { useCallback, useState } from 'react'
import { readClipping } from '../../adapters/newspaper'
import { usePlayerDisplay } from '../../shell/player-profiles-context'
import { useGameScreen } from '../../shell/screen-context'
import { LoadingRegion } from '../../ui/loading-region'
import { Button } from '../../ui/button'
import { Field, Form, Input, Select, Textarea } from '../../ui/form'
import { Timestamp } from '../../ui/timestamp'
import { useReports } from '../use-reports'
import { reportKindLabel } from '../report-preview'
import { ReportObservation } from '../report-observation'
import { PressLink, PressProblem } from './controls'
import { useRead, usePress, usePressAction } from './data'
import { pressArt, type PressSearch, type Ad, type Desk } from './model'
import styles from './newspaper.module.css'

function SourceTitle({ id }: { id: string }) {
  const { view } = useGameScreen()
  const u = view.binding.universe
  const result = useRead(useCallback(() => readClipping(u, id), [u, id]))
  return (
    <p>
      Attached clipping ·{' '}
      <PressLink search={{ section: 'article', clipping: id }}>
        {result.value?.headline ?? 'Open clipping'}
      </PressLink>
    </p>
  )
}
function ReportPicker({ onChange }: { onChange: (report: string) => void }) {
  const { model } = useGameScreen()
  const inbox = useReports(model, null)
  const reports =
    inbox.page?.items.filter((r) =>
      ['Combat', 'ContactLost', 'Espionage'].includes(r.kind),
    ) ?? []
  return (
    <div>
      <Field>
        Report to attach
        <Select value="" onChange={(e) => onChange(e.target.value)}>
          <option value="">Choose a report</option>
          {reports.map((r) => (
            <option value={r.id} key={r.id}>
              {reportKindLabel(r.kind)} ·{' '}
              {new Date(r.observed_at).toLocaleString()}
            </option>
          ))}
        </Select>
      </Field>
      {!!inbox.error && (
        <PressProblem
          operation="List reports for tip"
          message="Your reports couldn’t load."
          error={inbox.error}
          retry={inbox.retry}
        />
      )}
      {inbox.canLoadMore && (
        <Button type="button" variant="ghost" size="small" onClick={inbox.more}>
          Load older reports
        </Button>
      )}
      {inbox.page && !inbox.loading && !reports.length && (
        <small>No attachable reports on this page.</small>
      )}
    </div>
  )
}
export function TipForm({ search }: { search: PressSearch }) {
  const { api } = usePress()!
  const [body, setBody] = useState('')
  const [anonymous, setAnonymous] = useState(false)
  const [report, setReport] = useState(search.report ?? '')
  const [choosing, setChoosing] = useState(false)
  const [shareAppearance, setShareAppearance] = useState(false)
  const [sent, setSent] = useState(false)
  const action = usePressAction()
  const load = useCallback(
    () => api.query({ type: 'PreviewReport', report, anonymous }),
    [api, report, anonymous],
  )
  const preview = useRead(report ? load : null)
  const attachment = preview.value?.attachment
  if (sent)
    return (
      <section className={styles.inner} role="status">
        <h2>{search.clipping ? 'Correction request sent' : 'Tip delivered'}</h2>
        <p>
          The newsroom received your {anonymous ? 'anonymous' : 'signed'}{' '}
          submission.
        </p>
        <PressLink>Read the paper</PressLink>
      </section>
    )
  return (
    <section className={styles.inner}>
      <h2>{search.clipping ? 'Request a correction' : 'Send a tip'}</h2>
      {search.clipping && <SourceTitle id={search.clipping} />}
      <Form
        onSubmit={async (e) => {
          e.preventDefault()
          if (!body.trim() || (report && !attachment)) return
          const appearance =
            report && !anonymous && shareAppearance
              ? { share_appearance: true }
              : {}
          const ok = await action.send(
            search.clipping
              ? {
                  type: 'Dispute',
                  clipping: search.clipping,
                  body,
                  anonymous,
                  report: report || null,
                  ...appearance,
                }
              : {
                  type: 'SubmitTip',
                  body,
                  anonymous,
                  report: report || null,
                  ...appearance,
                  context: anonymous ? null : (search.context ?? null),
                },
          )
          if (ok) setSent(true)
        }}
      >
        {search.context && !anonymous && (
          <small>Source · {search.context}</small>
        )}
        <Field>
          {search.clipping
            ? 'What did we get wrong?'
            : 'What should the paper know?'}
          <Textarea
            required
            rows={5}
            maxLength={4000}
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </Field>
        <Field>
          Attribution
          <Select
            value={anonymous ? 'anonymous' : 'signed'}
            onChange={(e) => {
              setAnonymous(e.target.value === 'anonymous')
              setShareAppearance(false)
            }}
          >
            <option value="signed">Signed with my player name</option>
            <option value="anonymous">Anonymous to the newsroom</option>
          </Select>
        </Field>
        <small>
          {anonymous
            ? 'The game keeps a private submission record. Reporters receive your words without your name or source location.'
            : 'Reporters can attribute your words to you. Tips stay in the newsroom archive.'}
        </small>
        {report ? (
          <div className={styles.attachment}>
            <h3>Report shared with the newsroom</h3>
            {!anonymous && (
              <label className={styles.appearanceOption}>
                <input
                  type="checkbox"
                  checked={shareAppearance}
                  onChange={(e) => setShareAppearance(e.currentTarget.checked)}
                />
                Include my equipped ship appearances as illustration references
              </label>
            )}
            <LoadingRegion
              loading={preview.loading}
              label="Preparing report preview"
            >
              {preview.error ? (
                <PressProblem
                  operation="Preview report"
                  message="This report couldn’t be attached. Retry or remove it to send the tip."
                  error={preview.error}
                  retry={preview.refresh}
                />
              ) : null}
              {attachment && (
                <>
                  <small>
                    Observed{' '}
                    <Timestamp
                      value={attachment.observed_at}
                      defaultView="local"
                    />
                  </small>
                  <details open>
                    <summary>Report preview</summary>
                    <ReportObservation
                      shared
                      payload={attachment.payload}
                      playerNames={{}}
                    />
                  </details>
                </>
              )}
            </LoadingRegion>
            <Button
              type="button"
              variant="ghost"
              size="small"
              onClick={() => {
                setReport('')
                setShareAppearance(false)
                setChoosing(false)
              }}
            >
              Remove attachment
            </Button>
          </div>
        ) : choosing ? (
          <ReportPicker onChange={setReport} />
        ) : (
          <Button
            type="button"
            variant="secondary"
            size="small"
            onClick={() => setChoosing(true)}
          >
            Attach a report
          </Button>
        )}
        {action.error ? (
          <PressProblem
            operation={search.clipping ? 'Dispute clipping' : 'Submit tip'}
            message="Delivery wasn’t confirmed. Your text is here to retry."
            error={action.error}
          />
        ) : null}
        <Button
          type="submit"
          disabled={action.busy || !body.trim() || (!!report && !attachment)}
        >
          {action.busy
            ? 'Sending…'
            : search.clipping
              ? 'Send correction request'
              : 'Send tip'}
        </Button>
      </Form>
    </section>
  )
}
const images = [
  ['Salvage field', '/art/debris/debris-large.webp'],
  ['Moon', '/art/atlas/moon-01-640.webp'],
  ['Battleship', '/art/atlas/objects/battleship-640.webp'],
  ['Recycler', '/art/atlas/objects/recycler-640.webp'],
  ['Cargo ship', '/art/atlas/objects/large-cargo-640.webp'],
  ['Espionage probe', '/art/atlas/objects/espionage-probe-640.webp'],
] as const
export function Advertising({ clipping }: { clipping?: string }) {
  const { desk } = usePress()!
  return (
    <section className={styles.inner}>
      <h2>Place an ad</h2>
      <LoadingRegion
        loading={!desk.value && desk.loading}
        label="Loading your placement"
      >
        {desk.error ? (
          <PressProblem
            operation="Load placement"
            message="Your placement couldn’t load. Try again."
            error={desk.error}
            retry={desk.refresh}
          />
        ) : null}
        {desk.value && (
          <AdEditor
            key={desk.value.closes_at}
            desk={desk.value}
            clipping={clipping}
          />
        )}
      </LoadingRegion>
    </section>
  )
}
function AdEditor({ desk, clipping }: { desk: Desk; clipping?: string }) {
  const { view } = useGameScreen()
  const playerSymbol = usePlayerDisplay(view.binding.player)?.insignia
    ?.asset_url
  const placement = desk.placement
  const [kind, setKind] = useState<Ad['kind']>(placement?.kind ?? 'Classified')
  const [headline, setHeadline] = useState(placement?.headline ?? '')
  const [body, setBody] = useState(placement?.body ?? '')
  const [art, setArt] = useState(placement?.artwork ?? '')
  const [message, setMessage] = useState('')
  const [confirm, setConfirm] = useState(false)
  const action = usePressAction()
  const responseTo = clipping ?? placement?.clipping
  return (
    <>
      <p>
        One free placement per player in the next edition. Press time is{' '}
        <Timestamp value={desk.closes_at} defaultView="utc" />
      </p>
      {responseTo && <SourceTitle id={responseTo} />}
      <Form
        onSubmit={async (e) => {
          e.preventDefault()
          const ok = await action.send({
            type: 'PlaceAd',
            closes_at: desk.closes_at,
            kind,
            headline,
            body,
            artwork: kind === 'Display' && art ? art : null,
            clipping: responseTo ?? null,
          })
          if (ok) setMessage('Your ad is booked for the next edition.')
        }}
        onChange={() => setMessage('')}
      >
        <Field>
          Placement
          <Select
            value={kind}
            onChange={(e) => setKind(e.target.value as Ad['kind'])}
          >
            <option>Classified</option>
            <option>Display</option>
          </Select>
        </Field>
        <Field>
          Headline
          <Input
            required
            maxLength={120}
            value={headline}
            onChange={(e) => setHeadline(e.target.value)}
          />
        </Field>
        <Field>
          Ad copy
          <Textarea
            required
            maxLength={1200}
            rows={4}
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </Field>
        {kind === 'Display' && (
          <>
            <Field>
              Illustration
              <Select value={art} onChange={(e) => setArt(e.target.value)}>
                <option value="">Text only</option>
                {playerSymbol && (
                  <option value={playerSymbol}>My emblem symbol</option>
                )}
                {images.map(([label, src]) => (
                  <option key={src} value={src}>
                    {label}
                  </option>
                ))}
              </Select>
            </Field>
            {pressArt(art) && (
              <img
                className={styles.artSample}
                src={art}
                alt="Selected ad illustration"
              />
            )}
          </>
        )}
        <div className={styles.actions}>
          <Button disabled={action.busy || !headline.trim() || !body.trim()}>
            {placement ? 'Save placement' : 'Place ad'}
          </Button>
          {placement && (
            <Button
              type="button"
              variant="ghost"
              disabled={action.busy}
              onClick={() => setConfirm(!confirm)}
            >
              Withdraw ad
            </Button>
          )}
        </div>
      </Form>
      {confirm && (
        <div>
          <p>Remove your placement from the upcoming edition?</p>
          <div className={styles.actions}>
            <Button
              size="small"
              variant="secondary"
              disabled={action.busy}
              onClick={() => setConfirm(false)}
            >
              Keep ad
            </Button>
            <Button
              variant="destructive"
              size="small"
              disabled={action.busy}
              onClick={async () => {
                if (
                  await action.send({
                    type: 'WithdrawAd',
                    closes_at: desk.closes_at,
                  })
                ) {
                  setConfirm(false)
                  setMessage('Placement withdrawn.')
                }
              }}
            >
              Confirm withdrawal
            </Button>
          </div>
        </div>
      )}
      {message && <p role="status">{message}</p>}
      {action.error ? (
        <PressProblem
          operation="Change placement"
          message="The placement change wasn’t confirmed. Check the press time and retry."
          error={action.error}
        />
      ) : null}
    </>
  )
}
