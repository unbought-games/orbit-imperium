import { useState } from 'react'
import { useStore } from 'zustand'
import type { Coordinator } from '../../src/client-model/coordinator'
import type { Attempt } from '../../src/client-model/commands'
import { createGameStore } from '../../src/client-model/game-store'
import {
  mergeReportHeaders,
  projectedReportHeader,
} from '../../src/client-model/report-state'
import { readyFixture } from '../../src/test-support/bootstrap'
import { InboxSelection, InboxEdit } from '../../src/features/social/inbox-actions'
import { useInboxManagement } from '../../src/features/social/use-inbox-management'
import { mailKey } from '../../src/features/social/inbox-management'
import { mailItems } from '../../src/features/social/mail-items'
import { Button } from '../../src/ui/button'

// Only the command transport is controlled. The real hook, selection component,
// live protection check and authoritative header projection execute unchanged.
function preparedCleanup() {
  const store = createGameStore()
  const { snapshot } = readyFixture(4)
  store.setState({
    ready: true,
    binding: snapshot.candidate.binding,
    view: snapshot.view,
    reportHeaders: mergeReportHeaders(
      new Map(),
      ['one', 'two', 'protected'].map((id) => ({
        id,
        kind: 'Espionage',
        read: true,
        hidden: false,
        starred: id === 'protected',
        observed_at: 1000,
      })),
      '1',
    ),
  })
  let complete: ((status: 'rejected' | 'uncertain') => void) | undefined
  let submitted = 0
  const send: Coordinator['send'] = async (command) => {
    const commandId = `command-${++submitted}`
    const attempt: Attempt = {
      envelope: {
        protocol: 4,
        binding: store.getState().binding!,
        command_id: commandId,
        presence: null,
        command,
      },
      status: 'submitting',
      receipt: null,
      reconciled: false,
    }
    store.setState({ attempts: new Map([[commandId, attempt]]) })
    await new Promise<void>((resolve) => {
      complete = (status) => {
        store.setState({
          attempts: new Map([[commandId, { ...attempt, status }]]),
        })
        complete = undefined
        resolve()
      }
    })
    return commandId
  }
  return {
    store,
    send,
    binding:snapshot.candidate.binding,
    newCommandId:async()=>{throw Error('Unexpected social command')},
    markReportsRead:async()=>{throw Error('Unexpected read')},
    socialCommand:async()=>{throw Error('Unexpected social command')},
    refreshMailbox:async()=>{throw Error('Unexpected mailbox refresh')},
    finish: (status: 'rejected' | 'uncertain') => complete?.(status),
    submitted: () => submitted,
  }
}

export function ReportCleanupScenario() {
  const [model] = useState(preparedCleanup)
  const management = useInboxManagement(model,"Reports")
  const state = useStore(model.store)
  const reports = [...state.reportHeaders.keys()].map(
    (id) =>
      projectedReportHeader(state.reportHeaders, state.attempts.values(), id)!,
  )
  const shown=mailItems(null,reports,model.binding.player)
  return (
    <main>
      <input aria-label="Report note" />
      <textarea aria-label="Report draft" />
      <select aria-label="Report kind" defaultValue="all">
        <option value="all">All</option>
        <option value="espionage">Espionage</option>
      </select>
      <div
        contentEditable
        suppressContentEditableWarning
        role="textbox"
        aria-label="Rich note"
      >
        <span>Editable note</span>
      </div>
      <input type="checkbox" aria-label="Keyboard focus" />
      <div role="dialog" aria-label="Nonmodal report help">
        <Button>Read report help</Button>
      </div>
      <dialog aria-label="Modal report help">
        <Button>Read modal help</Button>
      </dialog>
      <InboxEdit editing={management.editing} toggle={management.toggleEdit} disabled={management.busy}/>
      {management.editing && <InboxSelection items={shown} chosen={shown.filter(row=>management.selected.has(mailKey(row)))} archived={false} busy={management.blocked} selectAll={()=>management.selectAll(shown)} run={management.run}/>}
      <ul aria-label="Visible reports">
        {reports
          .filter((row) => !row.hidden)
          .map((row) => (
            <li key={row.id}>{row.id}</li>
          ))}
      </ul>
      <output aria-label="Submitted commands">{model.submitted()}</output>
      <output aria-label="Stored archive flags">
        {[...state.reportHeaders.values()]
          .map((row) => String(row.header.hidden))
          .join(',')}
      </output>
      {management.failure && <p role="alert">{management.failure.condition}</p>}
      <Button onClick={() => model.finish('rejected')}>
        Deliver rejection
      </Button>
      <Button onClick={() => model.finish('uncertain')}>
        Deliver uncertainty
      </Button>
    </main>
  )
}
