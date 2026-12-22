// Turns psi-core's AcpEvents into timeline rows. Pure: the store passes in
// what to do when a file is written or the agent turns out to approve its own edits.

import type { AcpEvent, Item, OutsideFile, StagedFile, Step } from './types'

export interface EventHooks {
  /** The message the sign-in card resends once the agent is signed in. */
  lastText?: string
  fileWritten(path: string): void
  fileStaged(file: StagedFile): void
  writtenOutside(files: OutsideFile[]): void
  /** The agent wrote without asking: shown once per agent, ever. */
  selfApproves(): void
}

function stepsOf(list: Item[]): Step[] {
  const last = list.at(-1)
  if (last?.t === 'steps') return last.steps
  const g: Item = { t: 'steps', steps: [], open: true }
  list.push(g)
  return g.steps
}

function onUpdate(list: Item[], u: Record<string, any>) {
  const text = u.content?.text ?? ''
  switch (u.sessionUpdate) {
    case 'agent_message_chunk': {
      const last = list.at(-1)
      if (last?.t === 'agent' && !last.done) last.text += text
      else list.push({ t: 'agent', text, done: false })
      break
    }
    case 'agent_thought_chunk': {
      const last = list.at(-1)
      if (last?.t === 'thought') last.text += text
      else list.push({ t: 'thought', text })
      break
    }
    case 'tool_call': {
      const where = (u.locations ?? []).map((l: any) => l.path).filter(Boolean).join(', ')
      stepsOf(list).push({ id: u.toolCallId, title: u.title ?? u.kind ?? 'Tool', status: u.status ?? 'pending', detail: where || undefined })
      break
    }
    case 'tool_call_update':
      for (const it of list) {
        if (it.t !== 'steps') continue
        const st = it.steps.find(x => x.id === u.toolCallId)
        if (st) { st.status = u.status ?? st.status; if (u.title) st.title = u.title }
      }
      break
    case 'plan':
      list.push({ t: 'note', level: 'info', text: 'Plan: ' + (u.entries ?? []).map((x: any) => x.content).join(' → ') })
      break
  }
}

export function applyEvent(list: Item[], e: AcpEvent, hooks: EventHooks) {
  switch (e.type) {
    case 'update': onUpdate(list, e.update); break
    case 'permission': list.push({ t: 'perm', requestId: e.requestId, params: e.params }); break
    case 'fileWritten': hooks.fileWritten(e.path); break
    case 'fileStaged': hooks.fileStaged(e.file); break
    case 'writtenOutside': hooks.writtenOutside(e.files); break
    case 'refused': list.push({ t: 'note', level: 'warn', text: `Refused ${e.path}: ${e.reason}` }); break
    case 'selfApproves': hooks.selfApproves(); break
    case 'signIn': list.push({ t: 'signin', methods: e.methods, text: hooks.lastText ?? '' }); break
    case 'exited': list.push({ t: 'note', level: 'error', text: 'The agent process stopped.' }); break
  }
}
