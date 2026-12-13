import {
  createContext,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useState,
  type ReactNode,
} from 'react'
import { Disclosure } from '../../ui/disclosure'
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
  title,
  children,
}: {
  priority: number
  title: string
  children: ReactNode
}) {
  const id = useId()
  const { register, leader } = useContext(Story)!
  useLayoutEffect(() => register(id, priority), [register, id, priority])
  if (leader !== id)
    return (
      <Disclosure className={styles.chapter} summary={title}>
        {children}
      </Disclosure>
    )
  return (
    <header className={styles.hero}>
      <div className={styles.kicker}>System 101 · Mission log</div>
      <Heading level={2}>{title}</Heading>
      {children}
    </header>
  )
}
