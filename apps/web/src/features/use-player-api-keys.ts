import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { playerKeyApi, type PlayerApiKey } from '../adapters/player-api-keys'
import { HttpError } from '../adapters/http'

export function usePlayerApiKeys(universe: string, csrf: string) {
  const api = useMemo(() => playerKeyApi(universe, csrf), [universe, csrf])
  const [keys, setKeys] = useState<PlayerApiKey[]>()
  const [issued, setIssued] = useState<Awaited<ReturnType<typeof api.create>>>()
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const pending = useRef(false)
  const [revision, setRevision] = useState(0)
  const reload = useCallback(() => setRevision((n) => n + 1), [])
  useEffect(() => {
    let current = true
    setLoading(true)
    setError('')
    void api
      .list()
      .then((items) => {
        if (current) setKeys(items)
      })
      .catch(() => {
        if (current) setError('Could not load API keys.')
      })
      .finally(() => {
        if (current) setLoading(false)
      })
    return () => {
      current = false
    }
  }, [api, revision])

  async function change(work: () => Promise<void>) {
    if (pending.current || loading) return false
    pending.current = true
    setBusy(true)
    setError('')
    try {
      await work()
      return true
    } catch (e) {
      setError(
        e instanceof HttpError && e.status === 409
          ? 'You can have up to 20 active keys. Revoke an unused key to create another.'
          : 'Could not confirm the change. Reload your keys to check their current state.',
      )
      return false
    } finally {
      pending.current = false
      setBusy(false)
    }
  }

  return {
    keys,
    issued,
    loading,
    busy,
    error,
    reload,
    dismiss: () => setIssued(undefined),
    create: (name: string) =>
      change(async () => {
        const result = await api.create(name.trim())
        setKeys((items) => [result.key, ...(items ?? [])])
        setIssued(result)
      }),
    rename: (id: string, name: string) =>
      change(async () => {
        const key = await api.rename(id, name.trim())
        setKeys((items) => items?.map((item) => (item.id === id ? key : item)))
      }),
    revoke: (id: string) =>
      change(async () => {
        await api.revoke(id)
        setKeys((items) => items?.filter((item) => item.id !== id))
        setIssued((current) => (current?.key.id === id ? undefined : current))
      }),
  }
}
