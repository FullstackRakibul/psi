// Terminal mode: one PTY for an agent without ACP (aider, Crush). psi-core
// refuses to start it outside git-tracked folders; output goes to xterm.js.
import { defineStore } from 'pinia'
import { ref } from 'vue'
import { backend } from '../lib/api'
import type { TermOut } from '../lib/types'

export const useTerm = defineStore('term', () => {
  /** The agent whose terminal is open, or null. */
  const agentId = ref<string | null>(null)
  const id = ref<string | null>(null)
  const exited = ref(false)
  const error = ref<string | null>(null)
  let sink: ((o: TermOut) => void) | null = null

  function open(agent: string) { void stop(); agentId.value = agent; error.value = null; exited.value = false }
  /** Called by the pane once xterm.js knows its size. */
  async function start(cols: number, rows: number, onOut: (o: TermOut) => void) {
    if (!agentId.value) return
    sink = onOut
    try {
      id.value = await (await backend).termStart(agentId.value, cols, rows, o => { if (o.type === 'exited') exited.value = true; sink?.(o) })
    } catch (e) { error.value = String(e) }
  }
  async function write(data: string) { if (id.value) await (await backend).termWrite(id.value, data).catch(() => {}) }
  async function resize(cols: number, rows: number) { if (id.value) await (await backend).termResize(id.value, cols, rows).catch(() => {}) }
  async function stop() {
    const t = id.value; id.value = null; sink = null
    if (t) await (await backend).termStop(t).catch(() => {})
  }
  async function close() { await stop(); agentId.value = null }

  return { agentId, id, exited, error, open, start, write, resize, stop, close }
})
