import { Menu } from '@base-ui/react/menu'
import {
  Ban,
  Check,
  ChevronDown,
  UserRoundPlus,
  UsersRound,
} from 'lucide-react'
import { Button } from '../../ui/button'
import { mailScopes, type MailFolder } from './mail-folders'
import styles from './mailbox.module.css'
import menuStyles from './social-menu.module.css'
export type { MessageCategory } from './mail-folders'

type NavigationProps = {
  value: MailFolder
  onChange: (value: MailFolder) => void
}

export function MailTypeFilter({
  value,
  onChange,
  reports,
}: NavigationProps & { reports: boolean }) {
  return (
    <div
      className={styles.folderBar}
      role="group"
      aria-label="Message type"
      data-inbox-filters
    >
      {mailScopes
        .filter((name) => name !== 'Reports' || reports)
        .map((name) => (
          <button
            type="button"
            key={name}
            className={styles.folder}
            aria-pressed={name === value}
            onClick={() => onChange(name)}
          >
            {name === 'Inbox' ? 'All types' : name}
          </button>
        ))}
    </div>
  )
}

const contacts = [
  { name: 'Friends', icon: UsersRound },
  { name: 'Requests', icon: UserRoundPlus },
  { name: 'Blocks', icon: Ban },
] as const
export function ContactNavigation({ value, onChange }: NavigationProps) {
  const selected = contacts.find((c) => c.name === value)
  return (
    <Menu.Root>
      <Menu.Trigger
        aria-label="Contacts"
        title="Contacts"
        render={
          <Button
            variant="secondary"
            size="compact"
            className={styles.people}
            aria-pressed={!!selected}
          />
        }
      >
        <UsersRound size={16} />
        <span>Contacts</span>
        <ChevronDown size={16} />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner
          className={menuStyles.positioner}
          align="end"
          sideOffset={5}
          collisionPadding={12}
        >
          <Menu.Popup className={menuStyles.menu} aria-label="Contacts">
            <Menu.RadioGroup
              value={value}
              onValueChange={(next) => onChange(next as MailFolder)}
            >
              {contacts.map(({ name, icon: Icon }) => (
                <Menu.RadioItem
                  key={name}
                  value={name}
                  closeOnClick
                  className={menuStyles.menuItem}
                >
                  <Icon size={16} />
                  {name}
                  <Menu.RadioItemIndicator>
                    <Check size={16} />
                  </Menu.RadioItemIndicator>
                </Menu.RadioItem>
              ))}
            </Menu.RadioGroup>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}
