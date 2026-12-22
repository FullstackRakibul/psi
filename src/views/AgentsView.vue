<script setup lang="ts">
// Agents: the ACP Registry merged with the starter table and agents.json (in
// psi-core). Every card shows its licence and how it reaches a model. Nothing
// downloads until Install is clicked; psi-core checks binaries' sha256.
import { computed, onMounted, ref } from 'vue'
import { useAgents } from '../stores/agents'
import AgentTile from '../components/ui/AgentTile.vue'
import Blankslate from '../components/ui/Blankslate.vue'
import Button from '../components/ui/Button.vue'
import Label from '../components/ui/Label.vue'
import type { AgentCard, Connection } from '../lib/types'

type Filter = 'all' | 'free' | 'oddity' | 'installed'
const ag = useAgents()
const filter = ref<Filter>('all')
const query = ref('')
const filters: { id: Filter; label: string }[] = [{ id: 'all', label: 'All' }, { id: 'free', label: 'Free' }, { id: 'oddity', label: 'Oddity key' }, { id: 'installed', label: 'Installed' }]
const fits = (c: AgentCard, f: Filter) => f === 'all' || (f === 'free' && c.free) || (f === 'oddity' && c.route !== 'own') || (f === 'installed' && c.installed)
const matches = (c: AgentCard) => !query.value || (c.name + ' ' + c.description).toLowerCase().includes(query.value.toLowerCase())
const shown = computed(() => ag.cards.filter(c => fits(c, filter.value) && matches(c)))
const count = (f: Filter) => ag.cards.filter(c => fits(c, f)).length
const ROUTE = { oddity: 'Oddity key', own: 'Own sign-in', both: 'Oddity key or own sign-in' } as const
const HOW = { npx: 'npm package · needs Node 18+', uvx: 'Python package · needs uv', binary: 'Download · sha256 checked', manual: '', unavailable: '' } as const
const canInstall = (c: AgentCard) => ['npx', 'uvx', 'binary'].includes(c.install) && c.source !== 'custom'
const CONN: Record<Connection, string> = { oddity: 'Oddity key', own: 'own sign-in' }
const pickConn = (id: string, e: Event) => void ag.setConnection(id, (e.target as HTMLSelectElement).value as Connection)
onMounted(() => { if (!ag.cards.length) ag.load(); else void ag.checkAll() })
</script>

<template>
  <div class="agents scroll">
    <div class="top">
      <div>
        <h1>Agents</h1>
        <p class="muted">Any coding agent that speaks ACP, from the <a href="https://agentclientprotocol.com" target="_blank" rel="noreferrer">ACP Registry</a>. Each card shows its licence and how it reaches a model.</p>
      </div>
      <Button size="sm" :disabled="ag.loading" @click="ag.load(true)">{{ ag.loading ? 'Checking…' : 'Check the registry' }}</Button>
    </div>
    <p v-if="ag.notice" class="flash warn">{{ ag.notice }}</p>
    <p v-if="ag.error" class="flash bad" role="alert">{{ ag.error }}</p>
    <div class="bar">
      <div class="filters" role="radiogroup" aria-label="Filter agents">
        <button v-for="f in filters" :key="f.id" role="radio" :aria-checked="filter === f.id" :class="{ on: filter === f.id }" @click="filter = f.id">{{ f.label }} <span class="ct">{{ count(f.id) }}</span></button>
      </div>
      <input v-model="query" class="find" type="search" placeholder="Find an agent" aria-label="Find an agent" />
    </div>
    <Blankslate v-if="!shown.length" icon="◫" :title="ag.loading ? 'Loading agents…' : 'No agents match'" text="Try another filter. Agents that are not in the registry can be added to agents.json (see Settings)." />
    <div v-else class="grid">
      <article v-for="a in shown" :key="a.id" class="card fade">
        <AgentTile :name="a.name" />
        <div class="info">
          <h3>{{ a.name }} <span v-if="a.version" class="ver">{{ a.version }}</span></h3>
          <p class="desc">{{ a.description || a.launch?.program }}</p>
          <div class="labels">
            <Label :tone="a.free ? 'success' : 'default'">{{ a.license || 'Licence unknown' }}</Label>
            <Label tone="accent">{{ ROUTE[a.route] }}</Label>
            <Label v-if="a.selfApproves" tone="attention" title="Sends no permission requests: runs only in git-tracked folders so Revert always works">Approves its own edits</Label>
            <Label v-if="a.terminal" tone="done">Terminal mode</Label>
            <Label v-if="a.source === 'custom'">Custom · agents.json</Label>
          </div>
          <label v-if="a.route === 'both'" class="conn">Connect with
            <select :value="ag.ready[a.id]?.connection ?? 'own'" :aria-label="'How ' + a.name + ' reaches a model'" @change="pickConn(a.id, $event)">
              <option value="oddity">Oddity key</option><option value="own">Own sign-in</option>
            </select>
          </label>
          <p v-if="(a.installed || a.launch) && ag.ready[a.id]" class="state" :class="ag.ready[a.id].ok ? 'ok' : 'no'">
            <template v-if="ag.ready[a.id].ok">✓ Ready · {{ CONN[ag.ready[a.id].connection] }}</template>
            <template v-else>⚠ {{ ag.ready[a.id].reason }}</template>
          </p>
          <div class="act">
            <template v-if="canInstall(a)">
              <Button v-if="!a.installed" size="sm" variant="primary" :disabled="ag.busy.has(a.id)" @click="ag.install(a.id)">{{ ag.busy.has(a.id) ? 'Installing…' : 'Install' }}</Button>
              <Button v-if="a.update" size="sm" :disabled="ag.busy.has(a.id)" @click="ag.install(a.id)">Update to {{ a.version }}</Button>
              <Button v-if="a.installed" size="sm" variant="danger" :disabled="ag.busy.has(a.id)" @click="ag.uninstall(a.id)">Uninstall</Button>
              <span v-if="!a.installed" class="how">{{ HOW[a.install] }}</span>
            </template>
            <span v-else-if="a.hint && !ag.ready[a.id]" class="how">{{ a.hint }}</span>
          </div>
        </div>
      </article>
    </div>
  </div>
</template>

<style scoped>
.agents { flex: 1; padding: 24px 32px; }
.top { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
h1 { margin: 0; font-size: 28px; font-weight: 600; }
.top p { margin: 4px 0 0; }
.flash { margin: 16px 0 0; padding: 8px 12px; border: 1px solid; border-radius: var(--radius); font-size: 13px; }
.flash.warn { color: var(--attention); border-color: var(--attention); }
.flash.bad { color: var(--danger); border-color: var(--danger); }
.bar { display: flex; gap: 12px; align-items: center; margin: 20px 0; flex-wrap: wrap; }
.filters { display: flex; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
.filters button { border: 0; background: var(--bg); padding: 0 14px; height: 32px; font-size: 14px; color: var(--muted); display: inline-flex; gap: 6px; align-items: center; }
.filters button + button { border-left: 1px solid var(--border); }
.filters button.on { background: var(--selected); color: var(--fg); font-weight: 600; }
.ct { font-size: 12px; background: var(--selected); border-radius: 99px; padding: 0 6px; line-height: 18px; }
.find { height: 32px; min-width: 220px; padding: 0 10px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 16px; }
.card { display: flex; gap: 16px; padding: 16px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); }
.info { display: grid; gap: 8px; align-content: start; min-width: 0; flex: 1; }
h3 { margin: 0; font-size: 16px; }
.ver { font-size: 12px; font-weight: 400; color: var(--muted); font-family: var(--mono); }
.desc { margin: 0; font-size: 13px; color: var(--muted); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
.labels { display: flex; gap: 6px; flex-wrap: wrap; }
.act { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; min-height: 28px; }
.how { font-size: 12px; color: var(--muted); }
.conn { display: inline-flex; gap: 8px; align-items: center; font-size: 12px; color: var(--muted); }
.conn select { height: 26px; font-size: 12px; }
.state { margin: 0; font-size: 12px; overflow-wrap: anywhere; }
.state.ok { color: var(--primary); } .state.no { color: var(--attention); }
</style>
