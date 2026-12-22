// Agents: the merged catalogue from psi-core, plus Install / Uninstall.
// The rules (sha256, what may run) live in Rust; this store only keeps the list.
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { backend, type Backend } from '../lib/api'
import type { AgentCard, AgentList, Connection, Ready } from '../lib/types'

export const useAgents = defineStore('agents', () => {
  const cards = ref<AgentCard[]>([])
  const notice = ref<string | null>(null)
  const error = ref<string | null>(null)
  /** Ids with an install or uninstall in flight. */
  const busy = ref(new Set<string>())
  const loading = ref(false)
  /** Why each agent can or cannot start, from psi-core. */
  const ready = ref<Record<string, Ready>>({})
  /** What chat can start: installed, and not a terminal-mode agent. */
  const runnable = computed(() => cards.value.filter(c => c.launch && !c.terminal))
  /** What the composer's agent picker offers: ACP agents and terminal-mode agents that have a command. */
  const pickable = computed(() => cards.value.filter(c => c.launch))

  function take(l: AgentList) { cards.value = l.cards; notice.value = l.notice; void checkAll() }
  async function check(id: string) {
    // Await first, then merge: parallel checks must not overwrite each other.
    try { const r = await (await backend).agentReady(id); ready.value = { ...ready.value, [id]: r } } catch { /* unknown agent */ }
  }
  /** Re-check after anything that changes the answer: key, folders, installs, settings. */
  async function checkAll() { await Promise.all(cards.value.filter(c => c.launch || c.installed).map(c => check(c.id))) }
  async function setConnection(id: string, c: Connection) {
    try { error.value = null; const r = await (await backend).setConnection(id, c); ready.value = { ...ready.value, [id]: r } } catch (e) { error.value = String(e) }
  }

  async function load(refresh = false) {
    loading.value = true
    try { error.value = null; take(await (await backend).listAgents(refresh)) } catch (e) { error.value = String(e) } finally { loading.value = false }
  }

  async function act(id: string, run: (api: Backend) => Promise<AgentList>) {
    busy.value = new Set(busy.value).add(id)
    try { error.value = null; take(await run(await backend)) } catch (e) { error.value = String(e) } finally {
      const next = new Set(busy.value); next.delete(id); busy.value = next
    }
  }

  const install = (id: string) => act(id, api => api.installAgent(id))
  const uninstall = (id: string) => act(id, api => api.uninstallAgent(id))

  return { cards, notice, error, busy, loading, ready, runnable, pickable, load, install, uninstall, check, checkAll, setConnection }
})
