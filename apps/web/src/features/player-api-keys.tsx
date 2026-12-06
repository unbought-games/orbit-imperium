import { useRef, useState } from 'react'
import { useAuthSession } from '../shell/auth-context'
import { useGameScreen } from '../shell/screen-context'
import { universeApi } from '../adapters/api-path'
import { Button } from '../ui/button'
import { ConfirmationButton } from '../ui/confirmation-button'
import { Field, Form, Input } from '../ui/form'
import { LoadingRegion } from '../ui/loading-region'
import { Heading, Text } from '../ui/typography'
import { usePlayerApiKeys } from './use-player-api-keys'
import { copyReportLink } from './copy-report-link'
import linkStyles from '../ui/link.module.css'
import styles from './player-api-keys.module.css'

export function PlayerApiKeys() {
  const { runtime } = useAuthSession()
  const { view, universeName } = useGameScreen()
  if (runtime.status !== 'authenticated') return null
  return (
    <KeyManager
      key={view.binding.player}
      universe={view.binding.universe}
      universeName={universeName}
      csrf={runtime.session.csrf}
    />
  )
}

function KeyManager({
  universe,
  universeName,
  csrf,
}: {
  universe: string
  universeName: string
  csrf: string
}) {
  const api = usePlayerApiKeys(universe, csrf)
  const [name, setName] = useState('')
  const [edit, setEdit] = useState<{ id: string; name: string }>()
  const disabled = api.busy || api.loading
  return (
    <div className={styles.manager}>
      <Text>
        Give an app read-only access to the information your empire can see in{' '}
        {universeName}.{' '}
        <a
          className={linkStyles.link}
          href="/docs/authentication/"
          target="_blank"
          rel="noopener noreferrer"
          aria-label="API documentation (opens in a new tab)"
        >
          API documentation
        </a>
      </Text>
      {api.issued ? (
        <IssuedSecret
          name={api.issued.key.name}
          baseUrl={new URL(universeApi(universe), window.location.origin).href}
          secret={api.issued.secret}
          dismiss={api.dismiss}
        />
      ) : (
        <Form
          className={styles.form}
          onSubmit={async (event) => {
            event.preventDefault()
            if (name.trim() && (await api.create(name))) setName('')
          }}
        >
          <Field>
            Key name
            <Input
              value={name}
              onChange={(e) => setName(e.target.value)}
              maxLength={80}
              required
              placeholder="e.g. Report reader"
            />
          </Field>
          <Button
            type="submit"
            disabled={disabled || !api.keys || !name.trim()}
          >
            Create key
          </Button>
        </Form>
      )}
      {api.error && (
        <div role="alert">
          <Text tone="danger">{api.error}</Text>
          <Button variant="secondary" onClick={api.reload} disabled={disabled}>
            Reload keys
          </Button>
        </div>
      )}
      {!api.issued && (
        <section aria-label="Active keys">
          <Heading level={2}>Active keys</Heading>
          <LoadingRegion loading={api.loading} label="Loading API keys">
            {api.keys?.length === 0 && (
              <Text>No active keys for this empire.</Text>
            )}
            <ul className={styles.list}>
              {api.keys?.map((key) => (
                <li key={key.id}>
                  {edit?.id === key.id ? (
                    <Form
                      className={styles.form}
                      onSubmit={async (event) => {
                        event.preventDefault()
                        if (
                          edit.name.trim() &&
                          (await api.rename(key.id, edit.name))
                        )
                          setEdit(undefined)
                      }}
                    >
                      <Field>
                        New name
                        <Input
                          autoFocus
                          maxLength={80}
                          required
                          value={edit.name}
                          onChange={(e) =>
                            setEdit({ id: key.id, name: e.target.value })
                          }
                        />
                      </Field>
                      <div className={styles.actions}>
                        <Button
                          type="submit"
                          disabled={disabled || !edit.name.trim()}
                        >
                          Save
                        </Button>
                        <Button
                          variant="secondary"
                          type="button"
                          disabled={disabled}
                          onClick={() => setEdit(undefined)}
                        >
                          Cancel
                        </Button>
                      </div>
                    </Form>
                  ) : (
                    <>
                      <div>
                        <strong>{key.name}</strong>
                        <Text>
                          Created{' '}
                          {new Date(key.created_at).toLocaleDateString(
                            undefined,
                            { month: 'short', day: 'numeric', year: 'numeric' },
                          )}
                        </Text>
                      </div>
                      <div className={styles.actions}>
                        <Button
                          variant="secondary"
                          disabled={disabled}
                          onClick={() =>
                            setEdit({ id: key.id, name: key.name })
                          }
                          aria-label={'Rename ' + key.name}
                        >
                          Rename
                        </Button>
                        <ConfirmationButton
                          variant="secondary"
                          disabled={disabled}
                          dialogTitle={'Revoke ' + key.name + '?'}
                          review="Apps using this key will lose access to your empire."
                          cancelLabel="Keep key"
                          confirmLabel="Revoke key"
                          onConfirm={() => void api.revoke(key.id)}
                          aria-label={'Revoke ' + key.name}
                        >
                          Revoke
                        </ConfirmationButton>
                      </div>
                    </>
                  )}
                </li>
              ))}
            </ul>
          </LoadingRegion>
        </section>
      )}
    </div>
  )
}

function IssuedSecret({
  baseUrl,
  name,
  secret,
  dismiss,
}: {
  baseUrl: string
  name: string
  secret: string
  dismiss: () => void
}) {
  const input = useRef<HTMLInputElement>(null)
  const [message, setMessage] = useState('')
  return (
    <section className={styles.secret} aria-label="New API key">
      <Heading level={2}>Save your key</Heading>
      <Text>Copy this secret now. It is shown only once.</Text>
      <Field>
        Universe API URL
        <Input
          readOnly
          value={baseUrl}
          onFocus={(event) => event.target.select()}
        />
      </Field>
      <Field>
        {name} secret
        <Input
          ref={input}
          readOnly
          value={secret}
          autoComplete="off"
          spellCheck={false}
          onFocus={(event) => event.target.select()}
        />
      </Field>
      <div className={styles.actions}>
        <Button
          onClick={async () => {
            if (input.current)
              setMessage(
                (await copyReportLink(input.current))
                  ? 'Key copied.'
                  : 'Select the secret and copy it manually.',
              )
          }}
        >
          Copy key
        </Button>
        <Button variant="secondary" onClick={dismiss}>
          Done
        </Button>
      </div>
      {message && <Text role="status">{message}</Text>}
    </section>
  )
}
