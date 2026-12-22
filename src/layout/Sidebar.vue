<script setup lang="ts">
// The sidebar: New session, Views (list ↔ one row of icons), Sessions (takes the rest and
// scrolls by itself), and a lower block with Included folders and Teams that never pushes
// Sessions off screen. In rail mode only New session and the view icons remain.
import { computed, ref, watch } from 'vue'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import { useLayout } from '../stores/layout'
import { useAgents } from '../stores/agents'
import { ago } from '../lib/diff'
import type { Session } from '../lib/types'
import Icon from '../components/ui/Icon.vue'
import SideGroup from './SideGroup.vue'
import { VIEWS } from './views'

/** `full`: always the labelled sidebar (the drawer on narrow windows), never the rail. */
const props = defineProps<{ full?: boolean }>()

const app = useApp()
const nav = useNav()
const layout = useLayout()
const agents = useAgents()
const mod = navigator.platform.toLowerCase().includes('mac') ? '⌘' : 'Ctrl'

const counts = computed<Record<string, number | undefined>>(() => ({
  changes: app.changes.length || undefined,
  context: app.roots.length || undefined,
  agents: agents.cards.filter(a => a.installed).length || undefined,
}))

const q = ref('')
const showDone = ref(false)
const teamSids = computed(() => new Set(app.teams.flatMap(t => t.members.map(m => m.sessionId)).filter(Boolean)))
const filtered = computed(() => app.sessions.filter(s => !teamSids.value.has(s.id) && (!q.value || s.title.toLowerCase().includes(q.value.toLowerCase()))))
/** Active sessions grouped by project; the current folder's project first. */
const groups = computed(() => {
  const by: Record<string, Session[]> = {}
  for (const s of filtered.value.filter(s => s.status === 'active')) (by[s.project || 'Chats'] ??= []).push(s)
  return Object.entries(by).sort(([a], [b]) => (a === app.primary?.label ? -1 : b === app.primary?.label ? 1 : a.localeCompare(b)))
})
const done = computed(() => filtered.value.filter(s => s.status === 'done'))
const activeCount = computed(() => app.sessions.filter(s => s.status === 'active').length)

const naming = ref(false)
const teamName = ref('')
function makeTeam() { if (teamName.value.trim()) app.createTeam(teamName.value.trim()); teamName.value = ''; naming.value = false }
const tile = (i: number) => `var(--tile-${(i % 6) + 1})`
// The drawer closes once you pick a view or a session.
watch([() => nav.tab, () => app.currentId, () => app.view], () => { layout.drawer = false })
const rail = computed(() => !props.full && layout.isRail)
const permText = computed(() => ({ ask: 'asks before writes', auto: 'auto-approves edits', read: 'read only' }[app.perm]))
</script>

<template>
  <aside class="side" :class="{ 'is-rail': rail }" aria-label="Sidebar">
    <button class="newbtn" type="button" :title="`New session (${mod}+N)`" @click="app.newSession()">
      <Icon name="plus" :size="18" /><span class="lbl">New session</span><kbd class="lbl">{{ mod }} N</kbd>
    </button>

    <!-- Rail: view icons only. -->
    <nav v-if="rail" class="railnav" aria-label="Views">
      <button v-for="v in VIEWS" :key="v.id" type="button" class="ri" :class="{ on: nav.tab === v.id }" :title="v.label" :aria-current="nav.tab === v.id ? 'page' : undefined" @click="nav.go(v.id)">
        <Icon :name="v.icon" :size="22" />
      </button>
    </nav>

    <template v-else>
      <SideGroup id="views" title="Views">
        <nav class="vlist" aria-label="Views">
          <button v-for="v in VIEWS" :key="v.id" type="button" class="vrow" :class="{ on: nav.tab === v.id }" :aria-current="nav.tab === v.id ? 'page' : undefined" @click="nav.go(v.id)">
            <Icon :name="v.icon" :size="22" /><span class="t">{{ v.label }}</span><span v-if="counts[v.id]" class="ct">{{ counts[v.id] }}</span>
          </button>
        </nav>
        <template #folded>
          <nav v-if="!layout.open.views" class="vrowicons" aria-label="Views">
            <button v-for="v in VIEWS" :key="v.id" type="button" class="vi" :class="{ on: nav.tab === v.id }" :title="v.label" :aria-current="nav.tab === v.id ? 'page' : undefined" @click="nav.go(v.id)">
              <Icon :name="v.icon" :size="20" />
            </button>
          </nav>
        </template>
      </SideGroup>

      <SideGroup id="sessions" title="Sessions" :summary="activeCount" grow>
        <input v-model="q" class="search" type="search" placeholder="Search sessions" aria-label="Search sessions" />
        <section v-for="[project, list] in groups" :key="project">
          <div class="proj"><Icon name="folder" :size="14" />{{ project }}</div>
          <button v-for="s in list" :key="s.id" type="button" class="sess" :class="{ on: s.id === app.currentId && app.view === 'session', live: app.running[s.id] }" @click="app.openSession(s.id)">
            <span class="dt" />
            <span class="tt">{{ s.title }}</span>
            <small><template v-if="s.added || s.deleted"><span class="plus">+{{ s.added }}</span> <span class="minus">−{{ s.deleted }}</span> · </template>{{ app.agentName(s.agent) }} · {{ ago(s.updated) }}</small>
          </button>
        </section>
        <p v-if="!groups.length" class="empty">{{ q ? 'No session matches.' : `No sessions yet. Press ${mod} N and describe what to build.` }}</p>
        <button v-if="done.length" type="button" class="proj fold" @click="showDone = !showDone"><Icon name="chev" :size="14" :class="{ shut: !showDone }" />Done ({{ done.length }})</button>
        <template v-if="showDone">
          <button v-for="s in done" :key="s.id" type="button" class="sess done" @click="app.openSession(s.id)"><span class="dt" /><span class="tt">{{ s.title }}</span><small>{{ s.project }} · {{ ago(s.updated) }}</small></button>
        </template>
      </SideGroup>

      <div class="lower">
        <SideGroup id="folders" title="Included folders" :summary="`${app.included.length} of ${app.roots.length}`">
          <button v-for="(r, i) in app.roots" :key="r.id" type="button" class="frow" :class="{ off: !r.included }" :title="r.path" @click="nav.go('context')">
            <i class="sw" :style="{ background: tile(i) }" /><b>{{ r.label }}</b><small>{{ r.readOnly ? 'read only' : r.tracked ? 'git' : 'not tracked' }}</small>
          </button>
          <button type="button" class="lnk" @click="app.addFolder()"><Icon name="plus" :size="14" /> Add folder</button>
        </SideGroup>
        <SideGroup id="teams" title="Teams" :summary="app.teams.length">
          <button v-for="t in app.teams" :key="t.id" type="button" class="frow" :class="{ on: app.view === 'team' && app.teamId === t.id }" @click="app.openTeam(t.id)">
            <Icon name="users" :size="16" /><b>{{ t.name }}</b><small>{{ t.members.length }} agents</small>
          </button>
          <form v-if="naming" @submit.prevent="makeTeam"><input v-model="teamName" class="search" placeholder="Team name" aria-label="Team name" @keydown.esc="naming = false" /></form>
          <button v-else type="button" class="lnk" @click="naming = true"><Icon name="plus" :size="14" /> New team</button>
        </SideGroup>
      </div>
    </template>

    <button class="sovcard" type="button" :title="`Sovereign · ${permText}`" @click="nav.go('sovereign')">
      <img src="/psi-pencil.png" alt="" width="32" height="32" />
      <div class="lbl"><b>Sovereign</b><small>{{ permText }}</small></div>
    </button>
  </aside>
</template>

<style scoped>
.side { display: flex; flex-direction: column; min-height: 0; overflow: hidden; background: var(--subtle); border-right: 1px solid var(--border); }
.newbtn { display: flex; align-items: center; gap: 10px; margin: 10px; padding: 0 12px; height: 38px; border: 1px solid var(--border); border-radius: var(--radius-lg); background: var(--bg); font-weight: 600; flex: none; }
.newbtn :deep(.icon) { color: var(--brand); }
.newbtn:hover { background: var(--hover); }
.newbtn kbd { margin-left: auto; }
.side.is-rail .newbtn { justify-content: center; padding: 0; margin: 10px 8px; }
.side.is-rail .lbl, .side.is-rail .sovcard .lbl { display: none; }
.railnav { display: grid; gap: 4px; padding: 4px 8px; }
.ri, .vi { position: relative; display: grid; place-items: center; height: 40px; border: 0; border-radius: var(--radius); background: transparent; color: var(--muted); }
.ri:hover, .vi:hover { background: var(--hover); color: var(--fg); }
.ri.on, .vi.on { color: var(--fg); background: var(--selected); }
.ri.on::before { content: ''; position: absolute; left: -8px; top: 9px; bottom: 9px; width: 3px; border-radius: 0 3px 3px 0; background: var(--brand); }
.vrowicons { display: flex; gap: 2px; padding: 0 8px 8px; }
.vi { flex: 1; height: 36px; }
.vi.on::after { content: ''; position: absolute; left: 25%; right: 25%; bottom: 2px; height: 3px; border-radius: 3px; background: var(--brand); }
.vlist { display: grid; gap: 1px; padding: 0 8px 8px; }
.vrow { position: relative; display: flex; align-items: center; gap: 12px; height: 36px; padding: 0 10px; border: 0; border-radius: var(--radius); background: transparent; color: var(--fg); text-align: left; }
.vrow :deep(.icon) { color: var(--muted); }
.vrow:hover { background: var(--hover); }
.vrow.on { background: var(--selected); font-weight: 600; }
.vrow.on :deep(.icon) { color: var(--fg); }
.vrow.on::before { content: ''; position: absolute; left: -8px; top: 8px; bottom: 8px; width: 3px; border-radius: 0 3px 3px 0; background: var(--brand); }
.vrow .t { flex: 1; }
.ct { font-size: 12px; color: var(--muted); font-weight: 500; }
.search { display: block; width: calc(100% - 16px); margin: 0 8px 6px; height: 30px; padding: 0 10px; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius); font-size: 13px; }
.proj { display: flex; align-items: center; gap: 8px; padding: 8px 14px 2px; color: var(--muted); font-size: 12.5px; border: 0; background: none; width: 100%; text-align: left; }
.fold .shut { transform: rotate(-90deg); }
.sess { display: grid; grid-template-columns: 10px minmax(0, 1fr); gap: 2px 8px; width: calc(100% - 16px); margin: 0 8px; text-align: left; background: none; border: 0; border-radius: var(--radius); padding: 6px 8px; font-size: 13.5px; align-items: center; }
.sess:hover { background: var(--hover); }
.sess.on { background: var(--selected); }
.dt { width: 6px; height: 6px; border-radius: 50%; background: var(--muted); opacity: .6; }
.sess.on .dt { background: var(--brand); opacity: 1; }
.sess.live .dt { background: var(--brand); opacity: 1; animation: pulse 1.2s infinite; }
.tt { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sess small { grid-column: 2; color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.sess.done .tt { color: var(--muted); }
.empty { color: var(--muted); font-size: 13px; padding: 4px 16px; margin: 0; }
.lower { flex: none; max-height: 44%; overflow: auto; overscroll-behavior: contain; border-top: 1px solid var(--border); }
.frow { display: flex; align-items: center; gap: 10px; width: calc(100% - 16px); margin: 0 8px; padding: 5px 8px; border: 0; background: none; border-radius: var(--radius); text-align: left; font-size: 13px; }
.frow:hover, .frow.on { background: var(--hover); }
.frow b { flex: 1; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.frow small { color: var(--muted); font-size: 12px; }
.frow.off b { color: var(--faint); text-decoration: line-through; }
.sw { width: 10px; height: 10px; border-radius: 3px; flex: none; }
.lnk { display: flex; align-items: center; gap: 8px; margin: 2px 8px 8px; padding: 5px 8px; border: 0; background: none; color: var(--muted); font-size: 13px; }
.lnk:hover { color: var(--fg); }
.sovcard { display: flex; align-items: center; gap: 10px; margin-top: auto; padding: 10px 14px; border: 0; border-top: 1px solid var(--border); flex: none; background: transparent; color: inherit; text-align: left; font: inherit; cursor: pointer; width: 100%; }
.sovcard:hover { background: var(--subtle); }
.sovcard img { border-radius: 8px; image-rendering: auto; }
.sovcard .lbl { display: grid; line-height: 1.3; }
.sovcard small { color: var(--muted); font-size: 12px; }
.side.is-rail .sovcard { justify-content: center; padding: 10px 0; }
@keyframes pulse { 50% { opacity: .35; } }
</style>
