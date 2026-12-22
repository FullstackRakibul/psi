<script setup lang="ts">
// Sovereign: the routing table (.psi/sovereign.json), the Oddity model routes
// and the project skills. psi-core validates and saves every change and sends
// the whole view back; a choice that cannot be made is shown as text, not as a
// one-option dropdown, and every model choice carries its one-line reason.
import { computed, onMounted, ref } from 'vue'
import { backend } from '../lib/api'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import type { SovereignView } from '../lib/types'
import Button from '../components/ui/Button.vue'
import Icon, { type IconName } from '../components/ui/Icon.vue'

const app = useApp()
const nav = useNav()
const v = ref<SovereignView | null>(null)
const err = ref('')
const writers = computed(() => (v.value?.agents ?? []).filter(a => a.acp && a.installed))
/** As in the demo; any other skill gets the book. */
const SKILL_ICON: Record<string, IconName> = { architecture: 'compass', 'business-rules': 'scale', 'code-style': 'pen', commands: 'terminal', 'ui-kit': 'layout' }
const roleName = (id: string) => v.value?.roles.find(r => r.id === id)?.name ?? id

async function call(f: () => Promise<SovereignView>) {
  try { err.value = ''; v.value = await f() } catch (e) { err.value = String(e).replace(/^Error: /, '') }
}
onMounted(() => call(async () => (await backend).sovereignView()))
const setRoute = (role: string, agent: string, model: string) => call(async () => (await backend).setRoute(role, agent, model))
const setBudget = (n: number) => call(async () => (await backend).setBudget(Math.round(n)))
const toggle = (id: string, on: boolean) => call(async () => (await backend).toggleSkill(id, on))
const starter = () => call(async () => (await backend).createStarterSkills())
/** Writers list installed ACP agents; a current agent that is not one of them stays visible, marked. */
function options(current: string) {
  const list = writers.value.map(a => ({ id: a.id, name: a.name }))
  if (!list.some(a => a.id === current)) list.unshift({ id: current, name: `${v.value?.agents.find(a => a.id === current)?.name ?? current} (cannot run)` })
  return list
}
function openSkill(file: string) { void app.openFile(file); app.setRight('files'); nav.go('pencil') }
</script>

<template>
  <div class="sov scroll">
    <h1>Sovereign</h1>
    <p class="muted lead">The planner. For every request it writes a plan, picks a role, agent and model for each step, sends only the sections each step needs, and checks the result against your rules. It never writes code itself, and it waits for <b>Build it</b>.</p>
    <p v-if="err" class="err" role="alert">{{ err }}</p>
    <p v-if="v && !v.file" class="muted">Include a folder in Context first: the routing table and the skills live in its <code>.psi</code> folder.</p>

    <template v-if="v">
      <section class="box">
        <header><Icon name="crown" :size="18" /><b>Routing</b><span class="muted small">used for every new plan · you can still change a single plan</span></header>
        <div class="rows">
          <div class="head"><span>Role</span><span>Agent</span><span>Model</span><span>Writes</span></div>
          <div v-for="r in v.roles" :key="r.id" class="row">
            <div class="role"><span class="rico"><Icon :name="r.icon as IconName" :size="20" /></span><div><b>{{ r.name }}</b><p class="muted proc">{{ r.process.replace(/`/g, '') }}</p></div></div>
            <div class="cell">
              <span class="lab">Agent</span>
              <select v-if="r.writes" :value="v.routing.roles[r.id].agent" :aria-label="`Agent for ${r.name}`" @change="setRoute(r.id, ($event.target as HTMLSelectElement).value, v.routing.roles[r.id].model)">
                <option v-for="a in options(v.routing.roles[r.id].agent)" :key="a.id" :value="a.id">{{ a.name }}</option>
              </select>
              <span v-else class="fixed" title="Roles that never write are done by Sovereign itself">Sovereign</span>
            </div>
            <div class="cell">
              <span class="lab">Model</span>
              <select :value="v.routing.roles[r.id].model" :aria-label="`Model for ${r.name}`" @change="setRoute(r.id, v.routing.roles[r.id].agent, ($event.target as HTMLSelectElement).value)">
                <option v-for="m in v.models" :key="m.id" :value="m.id" :title="`${m.hint} · ${v.why[r.id][m.id]}`">{{ m.id }}</option>
              </select>
              <p class="why" :title="`${v.models.find(m => m.id === v!.routing.roles[r.id].model)?.hint ?? ''} · ${v.why[r.id][v.routing.roles[r.id].model]}`">{{ v.why[r.id][v.routing.roles[r.id].model] }}</p>
            </div>
            <div class="cell"><span class="lab">Writes</span><span class="tag" :class="{ warn: r.writes }">{{ r.writes ? 'yes, after review' : 'no' }}</span></div>
            <p v-if="v.problems[r.id]" class="problem">{{ v.problems[r.id] }}</p>
          </div>
        </div>
        <footer>
          <label class="budget">Budget per step <input type="number" min="1000" max="64000" step="500" :value="v.routing.budget" @change="setBudget(+($event.target as HTMLInputElement).value)" /> tokens</label>
          <span class="muted small mono path" :title="v.file ?? ''">{{ v.file }}</span>
        </footer>
      </section>

      <h2>Models</h2>
      <p class="muted sub">Route names inside your Oddity gateway. Sovereign picks the cheapest one that fits the role.</p>
      <div class="grid">
        <div v-for="m in v.models" :key="m.id" class="box card">
          <div class="top"><span class="big"><Icon name="server" :size="26" /></span><div><h3 class="mono">{{ m.id }}</h3><p class="muted">{{ m.hint }}</p></div></div>
          <div class="tags"><span v-if="m.cost" class="cost" :aria-label="`relative cost ${m.cost}`">{{ '●'.repeat(m.cost) }}</span><span v-else class="tag ok">free</span></div>
        </div>
      </div>

      <h2>Project skills</h2>
      <p class="muted sub">Short Markdown files in <code>.psi/skills</code>. Written once, given to every agent whose role needs them.</p>
      <div v-if="v.file && !v.skills.length" class="box empty">
        <p>No skills yet. The starter set has Architecture, Business rules, Code style, Commands and UI kit; edit them to fit your project.</p>
        <Button variant="primary" @click="starter">Create starter skills</Button>
      </div>
      <div class="grid">
        <div v-for="s in v.skills" :key="s.id" class="box card" :class="{ off: !s.enabled }">
          <div class="top">
            <span class="big"><Icon :name="SKILL_ICON[s.id] ?? 'book'" :size="26" /></span>
            <h3 class="grow">{{ s.name }}</h3>
            <label class="switch" :title="s.enabled ? 'Given to agents' : 'Not given to agents'"><input type="checkbox" :checked="s.enabled" :aria-label="`Use ${s.name}`" @change="toggle(s.id, ($event.target as HTMLInputElement).checked)" /><span /></label>
          </div>
          <button class="file mono" type="button" :title="`Open ${s.file}`" @click="openSkill(s.file)">{{ s.rel }}</button>
          <p v-if="s.problem" class="problem">{{ s.problem }}</p>
          <ul class="spec"><li v-for="(l, i) in s.lines" :key="i">{{ l.replace(/`/g, '') }}</li></ul>
          <div class="tags"><span v-for="r in s.roles" :key="r" class="tag">{{ roleName(r) }}</span></div>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.sov { flex: 1; padding: 24px 32px 40px; }
h1 { margin: 0; font-size: 28px; font-weight: 600; }
h2 { margin: 26px 0 2px; font-size: 18px; }
.lead { margin: 6px 0 18px; max-width: 760px; }
.sub { margin: 0 0 10px; }
.small { font-size: 12px; }
.err, .problem { color: var(--danger); font-size: 13px; margin: 4px 0; }
.box { border: 1px solid var(--border); border-radius: var(--radius-lg); background: var(--bg); }
.box > header { display: flex; align-items: center; gap: 10px; padding: 10px 14px; border-bottom: 1px solid var(--border); background: var(--subtle); border-radius: var(--radius-lg) var(--radius-lg) 0 0; flex-wrap: wrap; }
.box > footer { display: flex; align-items: center; gap: 14px; padding: 10px 14px; border-top: 1px solid var(--border); flex-wrap: wrap; min-width: 0; }
.rows { display: grid; }
.head, .row { display: grid; grid-template-columns: minmax(0, 1.2fr) minmax(150px, 180px) minmax(0, 1.3fr) auto; gap: 6px 16px; padding: 10px 14px; align-items: start; }
.head { font-size: 12px; color: var(--muted); padding-bottom: 0; }
.row { border-top: 1px solid var(--border); }
.row:first-of-type { border-top: 0; }
.role { display: flex; gap: 10px; align-items: flex-start; min-width: 0; }
.rico { width: 44px; height: 44px; border-radius: 10px; display: grid; place-items: center; background: var(--subtle); color: var(--fg); flex: none; }
.proc { margin: 2px 0 0; font-size: 12.5px; }
.cell { display: grid; gap: 4px; min-width: 0; }
.lab { display: none; font-size: 12px; color: var(--muted); }
select, .budget input { height: 32px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); padding: 0 8px; font: inherit; min-width: 0; }
.fixed { height: 32px; display: flex; align-items: center; font-weight: 600; }
.why { margin: 0; font-size: 12px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.problem { grid-column: 1 / -1; color: var(--attention); margin: 0; }
.tag { display: inline-flex; align-items: center; height: 22px; padding: 0 8px; border: 1px solid var(--border); border-radius: 999px; font-size: 12px; color: var(--muted); width: fit-content; }
.tag.warn { color: var(--attention); border-color: var(--attention); }
.tag.ok { color: var(--success); border-color: var(--success); }
.budget { display: inline-flex; gap: 8px; align-items: center; font-size: 13px; }
.budget input { width: 96px; }
.path { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; flex: 1; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 14px; }
.card { padding: 16px; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
.card.off { background: var(--subtle); }
.card.off h3, .card.off .spec { color: var(--muted); }
.top { display: flex; gap: 12px; align-items: center; min-width: 0; }
.top h3 { margin: 0; font-size: 16px; }
.top p { margin: 2px 0 0; font-size: 13px; }
.grow { flex: 1; min-width: 0; }
.big { width: 56px; height: 56px; border-radius: 14px; display: grid; place-items: center; background: var(--subtle); color: var(--accent); flex: none; }
/* The skill's path: its own line, cut with "…", full path in the tooltip. */
.file { display: block; width: 100%; text-align: left; border: 0; background: none; padding: 0; color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; cursor: pointer; }
.file:hover { color: var(--accent); text-decoration: underline; }
.spec { margin: 0; padding-left: 18px; font-size: 13px; display: grid; gap: 3px; }
.tags { display: flex; gap: 4px; flex-wrap: wrap; align-items: center; }
.cost { color: var(--accent); letter-spacing: 2px; }
.empty { padding: 16px; display: grid; gap: 10px; justify-items: start; margin-bottom: 14px; }
.empty p { margin: 0; }
.switch { position: relative; width: 36px; height: 20px; flex: none; cursor: pointer; }
.switch input { position: absolute; opacity: 0; inset: 0; margin: 0; cursor: pointer; }
.switch span { position: absolute; inset: 0; border-radius: 999px; background: var(--inset); transition: background .12s; pointer-events: none; }
.switch span::after { content: ''; position: absolute; top: 2px; left: 2px; width: 16px; height: 16px; border-radius: 50%; background: #fff; transition: transform .12s; box-shadow: 0 1px 2px rgba(0,0,0,.3); }
.switch input:checked + span { background: var(--brand); }
.switch input:checked + span::after { transform: translateX(16px); }
.switch input:focus-visible + span { outline: 2px solid var(--brand); outline-offset: 2px; }
@media (max-width: 1180px) {
  .head { display: none; }
  .row { grid-template-columns: 1fr 1fr; }
  .role { grid-column: 1 / -1; }
  .lab { display: block; }
}
@media (max-width: 640px) { .sov { padding: 18px 16px 32px; } }
@media (prefers-reduced-motion: reduce) { .switch span, .switch span::after { transition: none; } }
</style>
