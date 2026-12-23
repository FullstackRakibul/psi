// What a session's timeline keeps between runs. Rows are stored as (role, body)
// in psi-core's messages table; older sessions hold only 'user' and 'agent' rows
// with `{ text }`, and still load.

import type { Item, Step } from './types'

export type Stored = [role: string, body: Record<string, unknown>]

/** The stored form of a timeline row, or null for rows that only make sense live. */
export function toStored(it: Item): Stored | null {
  switch (it.t) {
    case 'user': return ['user', { text: it.text }]
    case 'agent': return ['agent', { text: it.text }]
    case 'thought': return ['thought', { text: it.text }]
    case 'steps': return it.steps.length ? ['steps', { steps: it.steps }] : null
    case 'note': return ['note', { level: it.level, text: it.text }]
    // A review card cannot be answered after a restart: keep what it asked and the answer.
    case 'perm': {
      const title = it.params.toolCall?.title ?? 'The agent wanted to make a change'
      return ['note', { level: 'info', text: `Review: ${title} · ${it.answer ?? 'not answered'}` }]
    }
    // The sign-in card is a live prompt; the resent message is stored on its own.
    case 'signin': return null
  }
}

const LEVELS = new Set(['info', 'warn', 'error'])

/** A stored row back as a timeline row; null for anything unrecognised. */
export function fromStored(role: string, body: any): Item | null {
  if (!body || typeof body !== 'object') return null
  const text = typeof body.text === 'string' ? body.text : ''
  switch (role) {
    case 'user': return { t: 'user', text }
    case 'agent': return { t: 'agent', text, done: true }
    case 'thought': return { t: 'thought', text }
    case 'steps': {
      if (!Array.isArray(body.steps)) return null
      // The turn is over: a step still running when it ended is not running now.
      const steps: Step[] = body.steps.map((s: Step) => ({ ...s, status: s.status === 'in_progress' ? 'pending' : s.status }))
      return { t: 'steps', steps, open: false }
    }
    case 'note': return { t: 'note', level: LEVELS.has(body.level) ? body.level : 'info', text }
    default: return null
  }
}
