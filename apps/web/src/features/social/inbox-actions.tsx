import { Menu } from '@base-ui/react/menu'
import { Archive, Ellipsis, MailCheck } from 'lucide-react'
import { routeTarget } from '../../shell/route-target'
import { useGameScreen } from '../../shell/screen-context'
import { Button } from '../../ui/button'
import { Link } from '../../ui/link'
import menuStyles from './social-menu.module.css'

export function InboxActions({
  mark,
  disabled,
  reports,
}: {
  mark?: () => void
  disabled: boolean
  reports: boolean
}) {
  const { body, universeName } = useGameScreen()
  return (
    <Menu.Root>
      <Menu.Trigger
        render={<Button variant="ghost" size="icon-touch" />}
        aria-label="Inbox actions"
        title="Inbox actions"
      >
        <Ellipsis size={16} />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner
          className={menuStyles.positioner}
          align="end"
          sideOffset={5}
          collisionPadding={12}
        >
          <Menu.Popup className={menuStyles.menu} aria-label="Inbox actions">
            {mark && (
              <Menu.Item
                className={menuStyles.menuItem}
                disabled={disabled}
                onClick={mark}
              >
                <MailCheck size={16} />
                Mark shown as read
              </Menu.Item>
            )}
            {reports && body && (
              <Menu.LinkItem
                render={
                  <Link {...routeTarget(universeName, 'reports', body.id)} />
                }
                className={menuStyles.menuItem}
              >
                <Archive size={16} />
                Manage reports
              </Menu.LinkItem>
            )}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}
