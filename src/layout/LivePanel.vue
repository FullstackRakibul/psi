<script setup lang="ts">
// The live panel beside Pencil: what is happening now. Idle, it shows what agents
// would receive; during a turn, which agent is working on which session.
import { computed } from 'vue'
import { useApp } from '../stores/app'
import { useLayout } from '../stores/layout'
import { useStaged } from '../stores/staged'
import Icon from '../components/ui/Icon.vue'

const app = useApp()
const layout = useLayout()
const working = computed(() => app.sessions.filter(s => app.running[s.id]))
const staged = useStaged()
const waiting = computed(() => (app.currentId ? staged.files[app.currentId] ?? [] : []))
</script>

<template>
  <aside class="live" :class="{ overlay: layout.narrow }" aria-label="Live panel">
    <div class="lhead">
      <Icon name="live" :size="18" /><b>Live</b><span class="grow" /><span class="muted note">what is happening now</span>
      <button v-if="layout.narrow" class="ib" type="button" aria-label="Close live panel" @click="layout.toggleLive()"><Icon name="x" :size="16" /></button>
    </div>

    <template v-if="working.length">
      <div v-for="s in working" :key="s.id" class="now">
        <span class="pulse on" />
        <div><b>{{ app.agentName(s.agent) }}</b><div class="muted sub">{{ s.title }}</div></div>
      </div>
    </template>
    <div v-else class="empty">
      <img src="/pencil.png" alt="" />
      <p><b>Quiet for now.</b></p>
      <p>When you ask for something, this panel shows the plan, the context each agent receives, the files it writes and the models it uses.</p>
    </div>

    <div class="lsec">
      <h4>Folders agents can see <span>{{ app.included.length }}</span></h4>
      <div v-for="r in app.included" :key="r.id" class="ctx"><span>{{ r.label }}<span v-if="r.role" class="muted"> · {{ r.role }}</span></span><span class="mono">{{ r.readOnly ? 'read only' : r.tracked ? 'git' : 'not tracked' }}</span></div>
      <p v-if="!app.included.length" class="muted small">No folder is included yet.</p>
    </div>
    <div v-if="waiting.length" class="lsec">
      <h4>Staged, not saved <span>{{ waiting.length }}</span></h4>
      <div v-for="f in waiting" :key="f.path" class="ctx"><span class="mono path">{{ app.shortPath(f.path) }}</span><span class="mono"><span class="plus">+{{ f.added }}</span> <span class="minus">−{{ f.deleted }}</span></span></div>
    </div>
    <div class="lsec">
      <h4>Writes</h4>
      <p class="small">{{ app.perm === 'ask' ? 'Every write waits in staging until you approve it.' : app.perm === 'auto' ? 'Writes go straight to disk, through the guard.' : 'Read only: nothing is written.' }}</p>
    </div>
  </aside>
</template>

<style scoped>
.live { display: flex; flex-direction: column; min-height: 0; overflow: auto; background: var(--subtle); border-left: 1px solid var(--border); }
.live.overlay { position: fixed; right: 0; top: var(--header); bottom: 0; width: min(var(--live-w), 92vw); z-index: 25; box-shadow: var(--shadow); }
.lhead { display: flex; align-items: center; gap: 8px; padding: 12px 16px; border-bottom: 1px solid var(--border); position: sticky; top: 0; background: var(--subtle); z-index: 1; }
.lhead b { font-size: 14px; }
.note { font-size: 12px; }
.grow { flex: 1; }
.now { display: flex; gap: 10px; align-items: center; padding: 14px 16px; border-bottom: 1px solid var(--border); }
.sub { font-size: 12px; }
.pulse { width: 10px; height: 10px; border-radius: 50%; background: var(--muted); flex: none; }
.pulse.on { background: var(--brand); animation: pulse 1.2s infinite; }
.empty { padding: 28px 16px; text-align: center; color: var(--muted); border-bottom: 1px solid var(--border); }
.empty img { height: 72px; width: auto; image-rendering: pixelated; margin: 4px 0 10px; transform: rotate(30deg); }
.empty p { margin: 0 0 6px; font-size: 13px; }
.empty b { color: var(--fg); }
.lsec { padding: 12px 16px; border-bottom: 1px solid var(--border); }
.lsec h4 { margin: 0 0 8px; font-size: 12px; color: var(--muted); text-transform: uppercase; letter-spacing: .04em; display: flex; }
.lsec h4 span { margin-left: auto; text-transform: none; letter-spacing: 0; }
.ctx { display: flex; justify-content: space-between; gap: 10px; font-size: 13px; padding: 3px 0; }
.ctx > span:first-child { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.ctx .mono { font-size: 12px; color: var(--muted); }
.small { font-size: 13px; margin: 0; }
@keyframes pulse { 50% { opacity: .35; } }
</style>
