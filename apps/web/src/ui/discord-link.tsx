import { classes } from './classes'
import styles from './discord-link.module.css'
import { CommunityLink } from './community-link'

export function DiscordLink({
  className,
  appearance = 'button',
}: {
  className?: string
  appearance?: 'button' | 'compact' | 'navigation'
}) {
  if (appearance === 'navigation')
    return (
      <CommunityLink
        href="https://discord.gg/AVMHp7jUcw"
        icon={
          <img
            src="/brand/discord-symbol-white.svg"
            width="24"
            height="18"
            alt=""
          />
        }
        title="Join Discord"
        description="Talk strategy with the community"
      />
    )
  const compact = appearance === 'compact'
  return (
    <a
      className={classes(styles.link, compact && styles.compact, className)}
      aria-label="Join Discord"
      href="https://discord.gg/AVMHp7jUcw"
    >
      <img
        src="/brand/discord-symbol-white.svg"
        width={compact ? 21 : 28}
        height={compact ? 16 : 21}
        alt=""
      />
      <span>Join Discord</span>
    </a>
  )
}
