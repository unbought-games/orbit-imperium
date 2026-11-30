import type { ReactNode } from 'react'
import { ArrowRight, CalendarDays } from 'lucide-react'
import { ButtonLinkAnchor } from '../ui/button'
import { DiscordLink } from '../ui/discord-link'
import { Eyebrow, Heading, Text } from '../ui/typography'
import { accountLinks } from './account-links'
import styles from './season-hero.module.css'

function SeasonHero({
  name,
  level,
  label,
  artwork,
  status,
  description,
  children,
}: {
  name: string
  level: 1 | 2
  label: string
  artwork: ReactNode
  status: ReactNode
  description: string
  children: ReactNode
}) {
  const id = name.toLowerCase()
  return (
    <section aria-labelledby={id} className={styles.hero}>
      {artwork}
      <div className={styles.content}>
        <Eyebrow className={styles.eyebrow}>{label}</Eyebrow>
        <Heading level={level} id={id} className={styles.heroTitle}>
          {name}
        </Heading>
        <p className={styles.status}>{status}</p>
        <Text className={styles.description}>{description}</Text>
        {children}
      </div>
    </section>
  )
}

export function SeasonHeroes({ signupEnabled }: { signupEnabled: boolean }) {
  return (
    <>
      <SeasonHero
        name="Andromeda"
        level={1}
        label="Current seasonal universe"
        artwork={
          <img
            className={`${styles.art} ${styles.capital}`}
            src="/art/orbital-capital/orbital-capital-1200.webp"
            srcSet="/art/orbital-capital/orbital-capital-768.webp 768w, /art/orbital-capital/orbital-capital-1200.webp 1200w, /art/orbital-capital/orbital-capital-1672.webp 1672w"
            sizes="100vw"
            width={1672}
            height={941}
            alt=""
            fetchPriority="high"
            decoding="async"
          />
        }
        status={
          <>
            <span className={styles.live} aria-hidden="true" />
            In progress
          </>
        }
        description="Build your homeworld, find an alliance, and launch your first fleet in Orbit Imperium’s free space strategy game."
      >
        <nav aria-label="Get started" className={styles.actions}>
          {signupEnabled && (
            <ButtonLinkAnchor href={accountLinks.signup}>
              Play free
            </ButtonLinkAnchor>
          )}
          <ButtonLinkAnchor
            href={accountLinks.login}
            variant={signupEnabled ? 'secondary' : 'primary'}
          >
            Sign in <ArrowRight size={16} aria-hidden="true" />
          </ButtonLinkAnchor>
        </nav>
      </SeasonHero>
      <SeasonHero
        name="Bullseye"
        level={2}
        label="Next seasonal universe"
        artwork={
          <img
            className={styles.art}
            src="/art/bullseye/bullseye-1536.webp"
            srcSet="/art/bullseye/bullseye-768.webp 768w, /art/bullseye/bullseye-1536.webp 1536w"
            sizes="100vw"
            width={1536}
            height={1024}
            alt=""
            decoding="async"
          />
        }
        status={
          <>
            <CalendarDays size={16} aria-hidden="true" />
            <time dateTime="2027-01">Opens January 2027</time>
          </>
        }
        description="Join our Discord to hear when pre-registration begins."
      >
        <DiscordLink />
      </SeasonHero>
    </>
  )
}
