import {
  createContext,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useState,
  type ReactNode,
} from 'react'
import { ChevronRight } from 'lucide-react'
import { Heading } from '../../ui/typography'
import styles from './briefing.module.css'

type Scenes = {
  leader?: string
  register: (id: string, priority: number) => () => void
}
const Story = createContext<Scenes | null>(null)

// Each chapter keeps its own access check and state. Register only mounted
// scenes, so a private or unavailable chapter cannot displace the public lead.
export function MissionStory({ children }: { children: ReactNode }) {
  const [scenes, setScenes] = useState<Record<string, number>>({})
  const register = useCallback((id: string, priority: number) => {
    setScenes((entries) => ({ ...entries, [id]: priority }))
    return () =>
      setScenes((entries) => {
        const rest = { ...entries }
        delete rest[id]
        return rest
      })
  }, [])
  const leader = Object.keys(scenes).sort((a, b) => scenes[b] - scenes[a])[0]
  return (
    <Story.Provider value={{ leader, register }}>
      <div className={styles.story}>
        {children}
        {!leader && (
          <header className={styles.hero}>
            <div className={styles.kicker}>Andromeda · Mission log</div>
            <Heading level={2}>System 101</Heading>
            <p>
              Wreckage is spilling through the wormhole. The Sons have marked it
              as theirs. Salvage what you can or send a probe to map the
              crossing.
            </p>
          </header>
        )}
      </div>
    </Story.Provider>
  )
}

export function MissionScene({
  priority,
  summary,
  title,
  children,
}: {
  priority: number
  summary?: string
  title: string
  children: ReactNode
}) {
  const id = useId()
  const { register, leader } = useContext(Story)!
  useLayoutEffect(() => register(id, priority), [register, id, priority])
  // The chapter stays mounted even when a higher-priority alert takes over.
  // Keep work the captain touched open, including when focus enters a dialog.
  const [expanded, setExpanded] = useState(false)
  const lead = leader === id
  const open = lead || expanded
  return (
    <section
      className={lead ? styles.hero : styles.chapter}
      style={{ order: -priority }}
    >
      <header hidden={!lead}>
        <div className={styles.kicker}>Andromeda · Mission log</div>
        <Heading level={2}>{title}</Heading>
      </header>
      <button
        type="button"
        hidden={lead}
        className={styles.chapterLink}
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setExpanded(!expanded)}
      >
        <ChevronRight size={16} aria-hidden />
        <span>
          {title}
          {summary && <span>{summary}</span>}
        </span>
      </button>
      <div
        id={id}
        hidden={!open}
        onFocusCapture={() => setExpanded(true)}
        onPointerDownCapture={() => setExpanded(true)}
      >
        {children}
      </div>
    </section>
  )
}
