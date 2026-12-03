import { useEffect, type ReactNode, type RefObject } from 'react'
import { ArrowRight, Search, UserRound } from 'lucide-react'
import { Button } from '../../ui/button'
import { Input } from '../../ui/form'
import { LoadingRegion } from '../../ui/loading-region'
import { useRankings } from '../use-rankings'
import type { Coordinator } from '../../client-model/coordinator'
import { PlayerName } from '../player-name'
import { MailProblem } from './mail-problem'
import styles from './mailbox.module.css'

export function PlayerPicker({
  model,
  self,
  select,
  input,
  beforeResults,
  errorSite,
}: {
  model: Coordinator
  self: string
  select: (id: string, name: string, keyboard: boolean) => void
  beforeResults?: ReactNode
  errorSite: string
  input: RefObject<HTMLInputElement | null>
}) {
  useEffect(() => {
    input.current?.focus()
  }, [input])
  const ranking = useRankings(model, self)
  const rows = ranking.window.rows.filter((p) => p.player !== self)
  return (
    <>
      <label className={styles.search}>
        <Search size={16} />
        <Input
          ref={input}
          aria-label="Find a recipient"
          placeholder="Search players by name"
          value={ranking.search}
          onChange={(e) => ranking.filter(e.target.value)}
        />
      </label>
      {!ranking.search.trim() && beforeResults}
      <LoadingRegion
        className={styles.recipientResults}
        loading={ranking.loading && !ranking.data}
        label="Loading players"
      >
        {rows.map((p) => (
          <button
            key={p.player}
            type="button"
            className={styles.recipient}
            onClick={(event) =>
              select(p.player, p.username, event.detail === 0)
            }
          >
            <UserRound size={16} aria-hidden="true" />
            <PlayerName
              player={p.player}
              fallback={p.username}
              interactive={false}
              linkAlliance={false}
            />
            <ArrowRight size={16} aria-hidden="true" />
          </button>
        ))}
        {ranking.data && !rows.length && <p>No matching players.</p>}
        {ranking.window.start > 0 && (
          <Button
            variant="ghost"
            onClick={() =>
              ranking.browse(Math.max(0, ranking.window.start - 50))
            }
          >
            Previous players
          </Button>
        )}
        {ranking.window.start + ranking.window.rows.length <
          ranking.window.count && (
          <Button
            variant="ghost"
            onClick={() => ranking.browse(ranking.window.start + 50)}
          >
            More players
          </Button>
        )}
      </LoadingRegion>
      {ranking.error && (
        <MailProblem
          message="The player directory couldn’t load. Try again."
          site={errorSite}
          operation="Load the recipient directory"
          condition={ranking.error}
          retry={ranking.refresh}
        />
      )}
    </>
  )
}
