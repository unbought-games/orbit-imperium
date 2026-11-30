import { Menu } from '@base-ui/react/menu'
import { Archive, Ellipsis, ListChecks, MailCheck } from 'lucide-react'
import type { RefObject } from 'react'
import { Button } from '../../ui/button'
import styles from './social-menu.module.css'

export function MobileInboxMenu({
  anchor,
  edit,
  markRead,
  archive,
  busy,
  canMarkRead,
}: {
  anchor: RefObject<HTMLButtonElement | null>
  edit: () => void
  markRead: () => void
  archive?: () => void
  busy: boolean
  canMarkRead: boolean
}) {
  return (
    <Menu.Root>
      <Menu.Trigger
        ref={anchor}
        aria-label="Inbox actions"
        title="Inbox actions"
        render={<Button variant="ghost" size="icon-large" />}
      >
        <Ellipsis size={16} />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner
          className={styles.positioner}
          align="end"
          collisionPadding={8}
        >
          <Menu.Popup className={styles.menu} aria-label="Inbox actions">
            <Menu.Item
              disabled={busy}
              onClick={edit}
              className={styles.menuItem}
            >
              <ListChecks size={16} />
              Select messages
            </Menu.Item>
            <Menu.Item
              disabled={busy || !canMarkRead}
              onClick={markRead}
              className={styles.menuItem}
            >
              <MailCheck size={16} />
              Mark shown as read
            </Menu.Item>
            {archive && (
              <Menu.Item
                disabled={busy}
                onClick={archive}
                className={styles.menuItem}
              >
                <Archive size={16} />
                Archive all…
              </Menu.Item>
            )}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}
