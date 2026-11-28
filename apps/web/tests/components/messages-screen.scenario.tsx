import { SocialSession } from '../../src/features/social/social-session'
import { useEffect, useState } from 'react'
import {
  createRootRoute,
  createRoute,
  createRouter,
  createMemoryHistory,
  RouterProvider,
} from '@tanstack/react-router'
import { Coordinator } from '../../src/client-model/coordinator'
import type { GamePort } from '../../src/client-model/commands'
import type { components } from '../../src/contracts'
import { useCommands } from '../../src/client-model/use-commands'
import { PlayerProfilesController } from '../../src/client-model/player-profiles'
import { PlayerProfilesContext } from '../../src/shell/player-profiles-context'
import { SessionContext } from '../../src/shell/session-context'
import { ScreenContext } from '../../src/shell/screen-context'
import { MessagesScreen } from '../../src/features/social/screen'
import { PendingCommands } from '../../src/client-model/pending-commands'
import { readyFixture, memoryStorage, id } from '../../src/test-support/bootstrap'
import { body } from '../../src/test-support/empire'
import { productionFixture } from '../../src/test-support/production'

type S = components['schemas']
const peer = id(800),
  now = 1700000000000
function message(n: number): S['SocialMessage'] {
  return {
    id: id(1000 + n),
    sequence: String(n),
    sender: peer,
    body: `Message ${n}`,
    sent_at: now + n,
  }
}
const contact: S['SocialContact'] = {
  player: peer,
  username: 'Nova',
  blocked: false,
  request: null,
  requested_by: null,
  accepted: true,
}
async function prepare() {
  const { session, snapshot } = readyFixture(4),
    view = snapshot.view
  if (view.protocol !== 4) throw Error('Modern Messages required')
  view.capabilities = [
    { capability: 'Transport', enabled: true, reason: 'Available' },
  ]
  view.bodies = [body]
  view.progression.production = [productionFixture(body)]
  const messages = [message(1), message(2)],
    requests: S['SocialQuery'][] = []
  const circulars: S['SocialCircular'][] = new URLSearchParams(
    location.search,
  ).has('incoming')
    ? [
        {
          id: id(557),
          sender: peer,
          sender_name: 'Nova',
          alliance: id(555),
          alliance_name: 'Starlight',
          alliance_tag: 'STAR',
          body: 'Escort assignments for tomorrow.',
          sent_at: now,
          read: false,
        },
      ]
    : []
  const alliance: S['AllianceDetail'] = {
    summary: {
      id: id(555),
      universe: view.binding.universe,
      name: 'Starlight',
      tag: 'STAR',
      member_count: 2,
      recruitment: 'Open',
    },
    public_text: '',
    revision: 1,
    leader: view.binding.player,
    permissions: ['SendCircular'],
    grantable_permissions: [],
  }
  const commands: S['SocialCommandRequest']['action'][] = []
  let viewerRevision = BigInt(view.viewer_revision)
  let sequence = 100,
    hidden = false,
    read = 0,
    fail = new URLSearchParams(location.search).has('failure')
  let gate: Promise<void> | undefined,
    release = () => {}
  const unexpected = async (): Promise<never> => {
    throw Error('Unexpected Messages scene request')
  }
  const recoveryMode = new URLSearchParams(location.search).has('recovery')
  const port: GamePort = {
    currentBinding: async (_, request_id) => recoveryMode ? {...snapshot.candidate, request_id} : unexpected(),
    settings: unexpected,
    view: async (context) =>
      structuredClone({
        ...view,
        ...context,
        viewer_revision: String(viewerRevision),
      }),
    quote: unexpected,
    submit: unexpected,
    receipt: unexpected,
    reports: async (context, cursor, _hidden, query) => {
      if (
        cursor ||
        !query ||
        query.kind !== null ||
        query.filter.hidden !== false
      )
        return unexpected()
      return {
        ...context,
        protocol: 4,
        viewer_revision: '0',
        sampled_at: now,
        as_of_ms: now,
        data: { items: [], has_more: false, next_cursor: null, as_of_ms: now },
      }
    },
    rankings: async (context) => ({
      ...context,
      sampled_at: now,
      processing_pending: false,
      players: [{ player: peer, username: 'Nova', rank: 1, points: '10' }],
    }),
    allianceQuery: async (context, query) => {
      if (query.type !== 'Mine') return unexpected()
      return {
        ...context,
        sampled_at: now,
        alliance,
        directory: [],
        directory_count: 0,
        applications: [],
      }
    },
    socialQuery: async (context, q) => {
      requests.push(q)
      const data: S['SocialView'] = {
        ...context,
        conversations: [],
        messages: [],
        circulars: [],
        contacts: [],
        contact: null,
        next_cursor: null,
      }
      if (q.type === 'Messages') {
        if (q.player !== peer) throw Error('Wrong selected conversation')
        const wait = gate
        gate = undefined
        await wait
        if (fail) {
          fail = false
          throw Error('History unavailable')
        }
        const cursor = q.after
          ? messages.findIndex((m) => m.id === q.after)
          : -1
        data.messages = structuredClone(messages.slice(cursor + 1))
        data.contact = contact
      } else if (q.type === 'Conversations') {
        if (!hidden)
          data.conversations = [
            {
              contact,
              latest: messages.at(-1)!,
              unread: messages.length > read,
            },
          ]
      } else if (q.type === 'Contacts')
        data.contacts = q.kind === 'Friends' ? [contact] : []
      else if (q.type === 'Circulars')
        data.circulars = structuredClone(circulars)
      else return unexpected()
      return data
    },
    socialCommand: async (_context, req) => {
      commands.push(req.action)
      if (req.action.type === 'Read') {
        const receipt = req.action.message
        read = messages.findIndex((m) => m.id === receipt) + 1
      } else if (
        req.action.type === 'Circular' &&
        req.action.alliance === alliance.summary.id
      ) {
        circulars.push({
          id: id(556),
          alliance: alliance.summary.id,
          alliance_name: 'Starlight',
          alliance_tag: 'STAR',
          sender: view.binding.player,
          sender_name: 'Commander',
          body: req.action.body,
          sent_at: now,
          read: true,
        })
      } else if (req.action.type === 'ReadCircular') {
        const action = req.action
        const item = circulars.find((c) => c.id === action.circular)
        if (!item) return unexpected()
        item.read = true
      } else if (req.action.type === 'Hide') hidden = true
      else if (recoveryMode && req.action.type === 'Send') {
        if (commands.filter(c => c.type === 'Send').length === 1) throw {status: 503, code: 'Unavailable'}
        messages.push({...message(messages.length + 1), sender: view.binding.player, body: req.action.body})
      } else return unexpected()
      return { command_id: req.command_id, message: null }
    },
  }
  const storage = memoryStorage()
  const platform = {
    pendingCommands: new PendingCommands(() => storage),
    newId: () => id(sequence++),
    monotonicNowMs: () => performance.now(),
    isOnline: () => true,
  }
  let model = new Coordinator(port, platform)
  await model.initialize(session, snapshot)
  if (recoveryMode) {
    try { await model.socialCommand({command_id: await model.newCommandId(), action: {type: 'Send', player: peer, body: 'Recovered message'}}) }
    catch { /* The saved envelope survives reconstructing the coordinator. */ }
    model = new Coordinator(port, platform)
    await model.initialize(session, snapshot)
  }
  return {
    model,
    view,
    requests,
    commands,
    recover: () => model.poll(),
    async invalidate() {
      viewerRevision++
      await model.onUpdate({
        binding: view.binding,
        cursor: String(viewerRevision),
        event: {
          type: 'Invalidate',
          minimum_viewer_revision: String(viewerRevision),
        },
      })
    },
    incoming() {
      messages.push(message(messages.length + 1))
    },
    fail() {
      fail = true
    },
    hold() {
      gate = new Promise((resolve) => {
        release = resolve
      })
    },
    release() {
      release()
    },
  }
}
const scene = await prepare()
const profiles = new PlayerProfilesController(async () => ({
  binding: scene.view.binding,
  request_id: id(99),
  players: [],
}))
declare global {
  interface Window {
    messagesScreen: typeof scene
  }
}
function Surface() {
  const commands = useCommands(null)
  const session = {
    model: scene.model,
    view: scene.view,
    commands,
    universeName: 'Andromeda',
    logout: async () => {},
  }
  useEffect(() => {
    window.messagesScreen = scene
    return () => {
      scene.release()
      Reflect.deleteProperty(window, 'messagesScreen')
    }
  }, [])
  return (
    <SessionContext.Provider value={session}>
      <ScreenContext.Provider
        value={{
          ...session,
          body,
          route: {
            page: 'messages',
            body: body.id,
            item: null,
            available: true,
            reason: '',
          },
          prepareDispatch: () => {
            throw Error('Unexpected Dispatch')
          },
        }}
      >
        <PlayerProfilesContext.Provider value={profiles}>
          <main>
            <SocialSession model={scene.model}>
              <MessagesScreen />
            </SocialSession>
          </main>
        </PlayerProfilesContext.Provider>
      </ScreenContext.Provider>
    </SessionContext.Provider>
  )
}
export function MessagesScenario() {
  const [router] = useState(() => {
    const root = createRootRoute({ component: Surface })
    return createRouter({
      routeTree: root.addChildren([
        createRoute({
          getParentRoute: () => root,
          path: '/u/$universe/b/$body/messages',
        }),
      ]),
      history: createMemoryHistory({
        initialEntries: [
          `/u/andromeda/b/${body.id}/messages${new URLSearchParams(location.search).has('list') ? '?folder=Conversations' : '?player=' + peer}`,
        ],
      }),
    })
  })
  return <RouterProvider router={router} />
}
