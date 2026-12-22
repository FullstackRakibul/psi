<script setup lang="ts">
// The shell: glass header, sidebar (or icon rail), the current view, and the live panel
// beside Pencil. The window never scrolls; each column scrolls on its own.
import { onMounted, onUnmounted } from 'vue'
import { useApp } from './stores/app'
import { useNav } from './stores/nav'
import { useTheme } from './stores/theme'
import { useLayout } from './stores/layout'
import AppHeader from './layout/AppHeader.vue'
import Sidebar from './layout/Sidebar.vue'
import LivePanel from './layout/LivePanel.vue'
import Icon from './components/ui/Icon.vue'
import { VIEWS } from './layout/views'
import PencilView from './views/PencilView.vue'
import ChangesView from './views/ChangesView.vue'
import AgentsView from './views/AgentsView.vue'
import ContextView from './views/ContextView.vue'
import SettingsView from './views/SettingsView.vue'
import SovereignView from './views/SovereignView.vue'

const app = useApp()
const nav = useNav()
const layout = useLayout()
useTheme()
onMounted(() => { void app.init(); addEventListener('keydown', keys) })
onUnmounted(() => removeEventListener('keydown', keys))
function keys(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey
  if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); app.newSession() }
  if (mod && e.key.toLowerCase() === 'b') { e.preventDefault(); layout.toggleRail() }
}
</script>

<template>
  <div class="shell" :class="{ phone: layout.phone }">
    <AppHeader />
    <div class="body" :class="{ rail: layout.isRail, withLive: nav.tab === 'pencil' && layout.liveShown && !layout.narrow }">
      <Sidebar v-if="!layout.phone" />
      <template v-if="layout.drawer">
        <div class="scrim" @click="layout.drawer = false" />
        <Sidebar full class="drawer" />
      </template>
      <main class="view">
        <PencilView v-if="nav.tab === 'pencil'" />
        <ChangesView v-else-if="nav.tab === 'changes'" />
        <AgentsView v-else-if="nav.tab === 'agents'" />
        <ContextView v-else-if="nav.tab === 'context'" />
        <SovereignView v-else-if="nav.tab === 'sovereign'" />
        <SettingsView v-else />
        <p v-if="app.error" class="err" role="alert">{{ app.error }} <button class="chip" @click="app.error = null">Dismiss</button></p>
      </main>
      <LivePanel v-if="nav.tab === 'pencil' && layout.liveShown" />
    </div>
    <nav v-if="layout.phone" class="bottom" aria-label="Views">
      <button v-for="v in VIEWS" :key="v.id" type="button" :class="{ on: nav.tab === v.id }" :aria-current="nav.tab === v.id ? 'page' : undefined" @click="nav.go(v.id)">
        <Icon :name="v.icon" :size="22" /><span>{{ v.label }}</span>
      </button>
    </nav>
  </div>
</template>

<style scoped>
.shell { height: 100%; display: flex; flex-direction: column; overflow: hidden; }
.body { flex: 1; min-height: 0; display: grid; grid-template-columns: var(--side-w) minmax(0, 1fr); }
.body.rail { grid-template-columns: var(--rail-w) minmax(0, 1fr); }
.body.withLive { grid-template-columns: var(--side-w) minmax(0, 1fr) var(--live-w); }
.body.rail.withLive { grid-template-columns: var(--rail-w) minmax(0, 1fr) var(--live-w); }
.phone .body, .phone .body.withLive { grid-template-columns: minmax(0, 1fr); }
.view { position: relative; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--bg); overflow: hidden; }
.err { position: absolute; left: 16px; right: 16px; bottom: 12px; margin: 0; background: var(--del-bg); border: 1px solid var(--danger); border-radius: var(--radius); padding: 8px 12px; font-size: 13px; z-index: 30; }
.body > .drawer { position: fixed; left: 0; top: var(--header); bottom: 0; width: min(var(--side-w), 86vw); z-index: 26; box-shadow: var(--shadow); }
.scrim { position: fixed; inset: var(--header) 0 0 0; z-index: 25; background: rgba(0, 0, 0, .25); }
.bottom { flex: none; display: flex; justify-content: space-around; padding: 6px 4px calc(6px + env(safe-area-inset-bottom)); background: var(--glass); backdrop-filter: saturate(180%) blur(20px); -webkit-backdrop-filter: saturate(180%) blur(20px); border-top: 1px solid var(--border); }
.bottom button { display: grid; justify-items: center; gap: 2px; flex: 1; border: 0; background: none; color: var(--muted); font-size: 11px; padding: 4px 0; border-radius: var(--radius); }
.bottom button.on { color: var(--accent); font-weight: 600; }
</style>
