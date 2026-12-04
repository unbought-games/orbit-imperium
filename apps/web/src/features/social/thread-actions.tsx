import { Menu } from '@base-ui/react/menu'
import {
  Ellipsis,
  EyeOff,
  ShieldBan,
  ShieldCheck,
  UserPlus,
  UserMinus,
  UserCheck,
} from 'lucide-react'
import type { SocialAction, SocialContact } from '../../client-model/social'
import { Fragment } from 'react'
import { Button } from '../../ui/button'
import { contactOptions } from './contact-options'
import styles from './social-menu.module.css'

const icons = {
  RequestFriend: UserPlus,
  AcceptFriend: UserCheck,
  RemoveFriend: UserMinus,
  Block: ShieldBan,
  Unblock: ShieldCheck,
}
export function ThreadActions({
  contact,
  self,
  run,
  busy,
  contactsDisabled = false,
  hide,
  label = 'Conversation options',
  inline = false,
}: {
  contact: SocialContact
  self: string
  run: (a: SocialAction) => Promise<boolean>
  busy: boolean
  contactsDisabled?: boolean
  hide?: () => Promise<void>
  label?: string
  inline?: boolean
}) {
  const items = [
    ...contactOptions(contact, self).map(({ label, action }) => ({
      label,
      Icon: icons[action.type],
      disabled: busy || contactsDisabled,
      perform: () => run(action),
    })),
    ...(hide
      ? [
          {
            label: 'Hide conversation',
            Icon: EyeOff,
            perform: hide,
            disabled: busy,
          },
        ]
      : []),
  ]
  if (inline)
    return (
      <div className={styles.inlineActions} role="group" aria-label={label}>
        {items.map(({ label, Icon, perform, disabled }) => (
          <Button
            key={label}
            variant="ghost"
            size="icon-large"
            aria-label={label}
            title={label}
            disabled={disabled}
            onClick={() => void perform()}
          >
            <Icon size={16} aria-hidden="true" />
          </Button>
        ))}
      </div>
    )
  return (
    <Menu.Root>
      <Menu.Trigger
        render={<Button variant="ghost" size="icon-touch" />}
        aria-label={label}
        title={label}
      >
        <Ellipsis size={16} aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner
          align="end"
          sideOffset={6}
          collisionPadding={12}
          className={styles.positioner}
        >
          <Menu.Popup className={styles.menu} aria-label={label}>
            {items.map(({ label, Icon, perform, disabled }, index) => (
              <Fragment key={label}>
                {hide && index === items.length - 1 && (
                  <Menu.Separator className={styles.separator} />
                )}
                <Menu.Item
                  className={styles.menuItem}
                  disabled={disabled}
                  onClick={() => void perform()}
                >
                  <Icon size={16} aria-hidden="true" />
                  {label}
                </Menu.Item>
              </Fragment>
            ))}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}
