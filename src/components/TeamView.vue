<script setup lang="ts">
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import Composer from './Composer.vue'
import Timeline from './Timeline.vue'

const app = useApp()
const adding = ref(false)
const free = computed(() => app.agents.filter(a => !app.team?.members.some(m => m.agentId === a.id)))
const shown = computed(() => {
  const ms = app.team?.members ?? []
  return app.teamLayout === 'single' ? ms.filter((_, i) => i === app.teamTarget) : ms
})
const initial = (id: string) => app.agentName(id).slice(0, 1).toUpperCase()
function add(e: Event) { const v = (e.target as HTMLSelectElement).value; if (v) void app.addMember(v); adding.value = false }
</script>

<template>
  <section v-if="app.team" class="team">
    <header class="h">
      <span class="ic">⚇</span><h2>{{ app.team.name }}</h2>
      <span class="grow" />
      <span class="dim">View</span>
      <div class="seg" role="radiogroup" aria-label="Layout">
        <button :class="{ on: app.teamLayout === 'grid' }" title="All members side by side" @click="app.teamLayout = 'grid'">▦</button>
        <button :class="{ on: app.teamLayout === 'single' }" title="One member" @click="app.teamLayout = 'single'">▢</button>
        <button :class="{ on: app.teamLayout === 'list' }" title="Stacked" @click="app.teamLayout = 'list'">☰</button>
      </div>
    </header>

    <div class="members">
      <button v-for="(m, i) in app.team.members" :key="m.agentId" class="pill" :class="{ on: i === app.teamTarget }" :title="m.role === 'leader' ? 'Leader' : 'Member'" @click="app.teamTarget = i">
        <span class="av">{{ initial(m.agentId) }}</span>{{ app.agentName(m.agentId) }}<span v-if="m.role === 'leader'" class="crown" aria-label="leader">♛</span>
        <span v-if="m.sessionId && app.running[m.sessionId]" class="live" />
      </button>
      <select v-if="adding" aria-label="Add member" @change="add"><option value="">Choose an agent…</option><option v-for="a in free" :key="a.id" :value="a.id">{{ a.name }}</option></select>
      <button v-else class="chip" :disabled="!free.length" @click="adding = true">＋ Add member</button>
      <button v-if="app.team.members[app.teamTarget]?.role === 'member'" class="chip" @click="app.removeMember(app.team.members[app.teamTarget].agentId)">Remove</button>
    </div>

    <div class="grid" :class="app.teamLayout">
      <article v-for="m in shown" :key="m.agentId" class="colm">
        <header><span class="av">{{ initial(m.agentId) }}</span><b>{{ app.agentName(m.agentId) }}</b><span v-if="m.role === 'leader'" class="crown">♛</span></header>
        <div class="scroll body"><Timeline v-if="m.sessionId" :session-id="m.sessionId" compact /></div>
      </article>
    </div>

    <div v-if="app.waking" class="waking" role="status">
      <div class="avs"><span v-for="m in app.team.members" :key="m.agentId" class="av big">{{ initial(m.agentId) }}</span></div>
      <b>Waking up the team…</b><span class="dim">Getting members ready</span>
      <div class="bar"><i /></div>
    </div>

    <div class="foot"><Composer team /></div>
  </section>
</template>

<style scoped>
.team { flex: 1; min-height: 0; display: flex; flex-direction: column; position: relative; }
.h { display: flex; align-items: center; gap: 10px; padding: 10px 16px; border-bottom: 1px solid var(--line); }
.h h2 { margin: 0; font-size: 16px; }
.grow { flex: 1; }
.seg { display: flex; background: var(--el); border-radius: 8px; padding: 3px; }
.seg button { border: 0; background: transparent; color: var(--mut); width: 30px; height: 26px; border-radius: 6px; }
.seg button.on { background: var(--acc); color: var(--on-accent); }
.members { display: flex; gap: 8px; align-items: center; padding: 8px 16px; border-bottom: 1px solid var(--line); flex-wrap: wrap; }
.pill { display: inline-flex; align-items: center; gap: 7px; border: 1px solid var(--line); background: var(--card); border-radius: 99px; padding: 3px 12px 3px 4px; font-weight: 500; position: relative; }
.pill.on { border-color: var(--acc); box-shadow: 0 0 0 1px var(--acc); }
.av { width: 24px; height: 24px; border-radius: 50%; background: var(--star); color: var(--on-accent); display: grid; place-items: center; font-size: 12px; font-weight: 700; flex: none; }
.av.big { width: 46px; height: 46px; font-size: 18px; border: 3px solid var(--bg); margin-left: -10px; }
.crown { color: var(--warn); }
.live { width: 7px; height: 7px; border-radius: 50%; background: var(--acc); animation: p 1s infinite; }
@keyframes p { 50% { opacity: .3; } }
.grid { flex: 1; min-height: 0; display: grid; gap: 1px; background: var(--line); grid-auto-flow: column; grid-auto-columns: minmax(280px, 1fr); overflow-x: auto; }
.grid.list { grid-auto-flow: row; grid-auto-rows: minmax(220px, 1fr); overflow-y: auto; }
.grid.single { grid-auto-columns: 1fr; }
.colm { background: var(--bg); display: flex; flex-direction: column; min-height: 0; }
.colm header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-bottom: 1px solid var(--line); font-size: 13px; }
.body { flex: 1; }
.waking { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 8px; background: color-mix(in srgb, var(--bg) 82%, transparent); backdrop-filter: blur(4px); z-index: 4; }
.avs { display: flex; padding-left: 10px; margin-bottom: 6px; }
.bar { width: 220px; height: 4px; border-radius: 99px; background: var(--el); overflow: hidden; }
.bar i { display: block; width: 25%; height: 100%; background: var(--acc); animation: slide 1.2s ease-in-out infinite; }
@keyframes slide { from { transform: translateX(-100%); } to { transform: translateX(400%); } }
.foot { padding: 8px 16px 14px; }
</style>
