import { type CSSProperties, useEffect, useRef, useState } from 'react'
import { useSetAtom } from 'jotai'
import { Pause, Play } from 'lucide-react'
import { useReducedMotion } from '../../ui/use-reduced-motion'
import { Button } from '../../ui/button'
import { orbTranscript, signalPhase } from './signal'
import styles from './wormhole.module.css'
import sky from './wormhole.webp'

// Stagger the fragments along a cone facing the viewer. Fixed phases also
// give the still exposure a complete spread on its very first frame.
const fragments = Array.from(
  { length: 54 },
  (_, i) =>
    ({
      '--bearing': `${i * 137.5}deg`,
      '--distance': `${19 + ((i * 7) % 15)}cqw`,
      '--phase': `-${(((i * 23) % 54) / 54) * (12 + (i % 7))}s`,
      '--period': `${12 + (i % 7)}s`,
      '--spin': i % 2 ? '290deg' : '-230deg',
      '--tilt': i % 5 ? '310deg' : '130deg',
    }) as CSSProperties,
)

export function Wormhole({ salvage }: { salvage: boolean }) {
  const controls = useRef<HTMLDivElement>(null)
  const reduced = useReducedMotion()
  const [paused, setPaused] = useState(false)
  const still = paused || reduced
  const setSignal = useSetAtom(signalPhase)
  useEffect(() => {
    setSignal(still ? 'quiet' : 'reading')
    if (still) return () => setSignal(null)
    const distortion = setTimeout(() => setSignal('breaking'), 1800)
    const collapse = setTimeout(() => setSignal('collapse'), 3000)
    const silence = setTimeout(() => setSignal('quiet'), 3950)
    return () => {
      clearTimeout(distortion)
      clearTimeout(collapse)
      clearTimeout(silence)
      setSignal(null)
    }
  }, [setSignal, still])
  // On a short phone the fixed command dock sits above the bottom navigation.
  // scroll-margin reserves both surfaces, without moving a fully visible log.
  function revealControls() {
    if (window.matchMedia('(max-width: 767px) and (max-height: 760px)').matches)
      controls.current?.scrollIntoView({
        block: 'nearest',
        behavior: 'instant',
      })
  }
  useEffect(() => {
    if (paused) revealControls()
  }, [paused])
  return (
    <section className={styles.observation} aria-label="System 101 wormhole">
      <figure className={styles.exposure} data-still={still || undefined}>
        <div className={styles.plate} aria-hidden="true">
          <img src={sky} alt="" width="1672" height="941" />
          {salvage && (
            <span className={styles.debris}>
              {fragments.map((style, index) => (
                <i key={index} style={style} />
              ))}
            </span>
          )}
          <span className={styles.stars}>
            <i />
            <i />
          </span>
        </div>
        <figcaption className={styles.legend}>
          <span className={styles.coordinates}>Galaxy 1 · System 101</span>
          <h2>Wormhole</h2>
        </figcaption>
      </figure>
      <p className={still ? styles.description : styles.srOnly}>
        {salvage && 'Pieces of wreckage tumble out of the wormhole. '}
        The red points on opposite edges flash in sync. Twice, a pause, then
        once.
      </p>
      <div ref={controls} className={styles.controls}>
        <details
          className={styles.transcript}
          onToggle={(event) => {
            if (event.currentTarget.open) revealControls()
          }}
        >
          <summary>Orb transcript</summary>
          <blockquote>“{orbTranscript}”</blockquote>
          <p>The signal cuts out before the last digit.</p>
        </details>
        {!reduced && (
          <Button
            variant="ghost"
            size="small"
            className={styles.playback}
            onClick={() => setPaused(!paused)}
          >
            {paused ? <Play size={16} /> : <Pause size={16} />}
            {paused ? 'Resume' : 'Still view'}
          </Button>
        )}
      </div>
    </section>
  )
}
