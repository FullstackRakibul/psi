<script setup lang="ts">
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import { ago } from '../lib/diff'
import type { Session } from '../lib/types'

const app = useApp()
const nav = useNav()
const q = ref('')
const searching = ref(false)
const showDone = ref(false)
const guide = ref(localStorage.getItem('psi.guide') !== 'hidden')

const teamSids = computed(() => new Set(app.teams.flatMap(t => t.members.map(m => m.sessionId)).filter(Boolean)))
const filtered = computed(() => app.sessions.filter(s => !teamSids.value.has(s.id) && (!q.value || s.title.toLowerCase().includes(q.value.toLowerCase()))))
const naming = ref(false)
const teamName = ref('')
function makeTeam() { if (teamName.value.trim()) app.createTeam(teamName.value.trim()); teamName.value = ''; naming.value = false }
const groups = computed(() => {
  const by: Record<string, Session[]> = {}
  for (const s of filtered.value.filter(s => s.status === 'active')) (by[s.project || 'Chats'] ??= []).push(s)
  return Object.entries(by).sort(([a], [b]) => (a === app.primary?.label ? -1 : b === app.primary?.label ? 1 : a.localeCompare(b)))
})
const done = computed(() => filtered.value.filter(s => s.status === 'done'))
const steps = [
  { t: 'Open a folder', d: 'Agents only see the folder you open. .env files stay hidden.' },
  { t: 'Start a session', d: 'Pitch an idea; the agent reads, plans, and asks before it writes.' },
  { t: 'Review changes', d: 'Every edit shows in Changes with a diff and a Revert button.' },
  { t: 'Run two agents at once', d: 'Open a second session with another agent on the same folder.' },
  { t: 'Add your Oddity key', d: 'One odd_… key; provider keys stay on the server.' },
]
const doneSteps = computed(() => [!!app.primary, app.sessions.length > 0, app.included.some(r => r.tracked), app.sessions.length > 1, !!app.keyPrefix])
function hideGuide() { guide.value = false; try { localStorage.setItem('psi.guide', 'hidden') } catch { /* ignore */ } }
</script>

<template>
  <aside class="side">
    <nav class="top">
      <button class="row" :class="{ on: app.view === 'home' }" @click="app.newSession()"><span class="ic">＋</span><span class="t">New session</span><kbd>Ctrl</kbd><kbd>N</kbd></button>
    </nav>

    <div class="head"><b>Included folders</b><button class="ib" title="Manage folders" @click="nav.go('context')">⚙</button></div>
    <div class="teams">
      <button v-for="r in app.roots" :key="r.id" class="row" :class="{ off: !r.included }" :title="r.path" @click="nav.go('context')"><span class="ic">{{ r.included ? '▣' : '▢' }}</span><span class="t">{{ r.label }}</span><span class="dim cnt">{{ r.role || (r.tracked ? 'git' : 'untracked') }}</span></button>
      <button class="row" @click="app.addFolder()"><span class="ic">＋</span><span class="t">Add folder</span></button>
    </div>

    <div class="head"><b>Teams</b><button class="ib" title="New team" @click="naming = !naming">＋</button></div>
    <form v-if="naming" class="tf" @submit.prevent="makeTeam"><input v-model="teamName" class="search" placeholder="Team name" aria-label="Team name" /></form>
    <div class="teams">
      <button v-for="t in app.teams" :key="t.id" class="row" :class="{ on: app.view === 'team' && app.teamId === t.id }" @click="app.openTeam(t.id)">
        <span class="ic">⚇</span><span class="t">{{ t.name }}</span><span class="dim cnt">{{ t.members.length }} agents</span>
      </button>
    </div>

    <div class="head">
      <b>Sessions</b>
      <button class="ib" title="Search sessions" @click="searching = !searching">⌕</button>
    </div>
    <input v-if="searching" v-model="q" class="search" placeholder="Search sessions" aria-label="Search sessions" />

    <div class="list scroll">
      <section v-for="[project, list] in groups" :key="project">
        <div class="proj"><span class="ic">▭</span>{{ project }}</div>
        <button v-for="s in list" :key="s.id" class="sess" :class="{ on: s.id === app.currentId && app.view === 'session' }" @click="app.openSession(s.id)">
          <span class="bullet" :class="{ live: app.running[s.id] }" />
          <span class="st">{{ s.title }}</span>
          <span class="meta">
            <span v-if="s.added || s.deleted"><span class="plus">+{{ s.added }}</span> <span class="minus">−{{ s.deleted }}</span> · </span>
            {{ app.agentName(s.agent) }} · {{ ago(s.updated) }}
          </span>
        </button>
      </section>
      <p v-if="!groups.length" class="empty">No sessions yet. Press <kbd>Ctrl</kbd> <kbd>N</kbd> and pitch an idea.</p>
      <button class="proj fold" @click="showDone = !showDone"><span class="ic">{{ showDone ? '▾' : '▸' }}</span>Done ({{ done.length }})</button>
      <template v-if="showDone">
        <button v-for="s in done" :key="s.id" class="sess done" @click="app.openSession(s.id)"><span class="bullet" /><span class="st">{{ s.title }}</span><span class="meta">{{ s.project }} · {{ ago(s.updated) }}</span></button>
      </template>
    </div>

    <section v-if="guide" class="guide">
      <header><b>Get started</b> <span class="dim">{{ doneSteps.filter(Boolean).length }} of 5</span><button class="ib" aria-label="Hide" @click="hideGuide">✕</button></header>
      <div v-for="(s, i) in steps" :key="s.t" class="g" :class="{ ok: doneSteps[i] }"><span class="ck">{{ doneSteps[i] ? '✓' : '' }}</span><div><b>{{ s.t }}</b><p>{{ s.d }}</p></div></div>
    </section>
  </aside>
</template>

<style scoped>
.side { background: var(--side); border-right: 1px solid var(--line); display: flex; flex-direction: column; min-height: 0; }
.top { padding: 8px; display: grid; gap: 2px; }
.row { display: flex; align-items: center; gap: 10px; border: 0; background: transparent; padding: 6px 8px; border-radius: 6px; text-align: left; min-height: 34px; }
.row:hover, .row.on { background: var(--el); }
.row .t { flex: 1; }
.row.off .t { color: var(--faint); text-decoration: line-through; }
.ic { width: 16px; text-align: center; color: var(--mut); flex: none; }
.dot { color: var(--acc); font-size: 10px; }
.head { display: flex; align-items: center; justify-content: space-between; padding: 8px 10px 4px 14px; }
.teams { padding: 0 8px; display: grid; gap: 2px; }
.cnt { font-size: 11px; }
.tf { display: grid; }
.search { margin: 0 10px 6px; background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 6px 8px; }
.list { flex: 1; padding: 0 8px 8px; }
.proj { display: flex; align-items: center; gap: 8px; padding: 8px 6px 2px; color: var(--mut); font-size: 13px; border: 0; background: transparent; width: 100%; text-align: left; }
.sess { display: grid; grid-template-columns: 14px minmax(0, 1fr); gap: 0 6px; width: 100%; border: 0; background: transparent; text-align: left; padding: 6px 8px 6px 18px; border-radius: 6px; }
.sess:hover, .sess.on { background: var(--el); }
.bullet { width: 7px; height: 7px; border-radius: 50%; background: var(--dim); margin-top: 7px; }
.bullet.live { background: var(--acc); animation: p 1s infinite; }
@keyframes p { 50% { opacity: .3; } }
.st { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { grid-column: 2; font-size: 12px; color: var(--dim); }
.done .st { color: var(--mut); }
.empty { color: var(--dim); font-size: 13px; padding: 8px; }
.guide { margin: 8px; border: 1px solid var(--line); border-radius: 10px; background: var(--card); padding: 8px 10px; max-height: 40%; overflow: auto; }
.guide header { display: flex; align-items: center; gap: 6px; }
.guide header .ib { margin-left: auto; }
.g { display: flex; gap: 10px; padding: 6px 0; }
.g p { margin: 2px 0 0; font-size: 12.5px; color: var(--mut); }
.ck { width: 18px; height: 18px; border-radius: 50%; border: 1.5px solid var(--dim); flex: none; display: grid; place-items: center; font-size: 11px; margin-top: 2px; }
.g.ok .ck { background: var(--ok); border-color: var(--ok); color: var(--on-primary); }
.g.ok b { color: var(--mut); text-decoration: line-through; }
</style>
