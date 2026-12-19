import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react'
import { listEditions, newspaperApi } from '../../adapters/newspaper'
import { useAuthSession } from '../../shell/auth-context'
import { useGameSession } from '../../shell/session-context'
import { bindingKey } from '../../client-model/commands'
import { definiteMutationResponse } from '../../client-model/command-window'
import type { Action } from './model'

export function useRead<T>(
  read: (() => Promise<T>) | null,
  refreshOnFocus = false,
  initialValue?: T,
  // A changed credential can rebuild the transport while the same resource
  // is still on screen. Keep its last result during revalidation.
  key: string | typeof read = read,
) {
  const initialRead = useRef(read)
  const [revision, setRevision] = useState(0)
  const refresh = useCallback(() => setRevision((n) => n + 1), [])
  const [result, setResult] = useState<{
    key: typeof key
    value?: T
    error?: unknown
    loading: boolean
    settled: boolean
  }>({
    key: initialValue === undefined ? null : key,
    value: initialValue,
    settled: initialValue !== undefined,
    loading: false,
  })
  useEffect(() => {
    if (
      !read ||
      (read === initialRead.current &&
        initialValue !== undefined &&
        revision === 0)
    )
      return
    let live = true
    setResult((old) => ({
      key,
      value: old.key === key ? old.value : undefined,
      settled: old.key === key && old.settled,
      loading: true,
    }))
    void read().then(
      (value) => {
        if (live) setResult({ key, value, settled: true, loading: false })
      },
      (error) => {
        if (live)
          setResult((old) => ({ ...old, error, settled: true, loading: false }))
      },
    )
    return () => {
      live = false
    }
  }, [read, revision, initialValue, key])
  useEffect(() => {
    if (!refreshOnFocus || !read) return
    let frame = 0
    const revisit = () => {
      if (document.hidden || frame) return
      // Returning to a tab can fire both visibilitychange and focus.
      frame = requestAnimationFrame(() => {
        frame = 0
        refresh()
      })
    }
    document.addEventListener('visibilitychange', revisit)
    window.addEventListener('focus', revisit)
    const interval = window.setInterval(revisit, 120_000)
    return () => {
      cancelAnimationFrame(frame)
      document.removeEventListener('visibilitychange', revisit)
      window.removeEventListener('focus', revisit)
      window.clearInterval(interval)
    }
  }, [read, refresh, refreshOnFocus])
  return {
    ...(result.key === key
      ? result
      : {
          loading: !!read,
          settled: false,
          value: undefined,
          error: undefined,
        }),
    refresh,
  }
}
function usePressSession(enabled: boolean) {
  const { view, model } = useGameSession()
  useEffect(() => {
    model.setNewspaperEnabled(enabled)
    return () => model.setNewspaperEnabled(false)
  }, [model, enabled])
  const { runtime } = useAuthSession()
  const { account, universe, epoch, player } = view.binding
  const csrf = runtime.status === 'authenticated' ? runtime.session.csrf : ''
  const api = useMemo(
    () => newspaperApi({ account, universe, epoch, player }, csrf),
    [account, universe, epoch, player, csrf],
  )
  const readLatest = useCallback(
    () => listEditions(universe, undefined, 1),
    [universe],
  )
  const latest = useRead(enabled ? readLatest : null, true)
  const readDesk = useCallback(() => api.query({ type: 'Desk' }), [api])
  const desk = useRead(enabled ? readDesk : null, true)
  return {
    api,
    scope: bindingKey(view.binding),
    latest,
    desk,
    newId: model.newCommandId,
  }
}
const PressContext = createContext<ReturnType<typeof usePressSession> | null>(
  null,
)
export function PressProvider({
  children,
  enabled,
}: {
  children: ReactNode
  enabled: boolean
}) {
  const session = usePressSession(enabled)
  return (
    <PressContext.Provider value={enabled ? session : null}>
      {children}
    </PressContext.Provider>
  )
}
export const usePress = () => useContext(PressContext)
export function usePressAction() {
  const press = usePress()!
  const pending = useRef<{ key: string; id: string } | null>(null)
  const locked = useRef(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<unknown>(null)
  async function send(action: Action) {
    if (locked.current) return false
    locked.current = true
    setBusy(true)
    setError(null)
    const key = JSON.stringify(action)
    try {
      if (pending.current?.key !== key)
        pending.current = { key, id: await press.newId() }
      const receipt = await press.api.command(action, pending.current.id)
      if (receipt.command_id !== pending.current.id)
        throw Error('Receipt belongs to a different command')
      pending.current = null
      press.desk.refresh()
      return true
    } catch (cause) {
      if (definiteMutationResponse(cause)) pending.current = null
      setError(cause)
      return false
    } finally {
      locked.current = false
      setBusy(false)
    }
  }
  return { send, busy, error }
}
