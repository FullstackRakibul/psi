<script setup lang="ts">
import { computed, onMounted, onUnmounted } from 'vue'
import { useApp } from './stores/app'
import { useNav, type Tab } from './stores/nav'
import { useTheme } from './stores/theme'
import AppHeader from './components/AppHeader.vue'
import UnderlineNav from './components/ui/UnderlineNav.vue'
import ChatView from './views/ChatView.vue'
import ChangesView from './views/ChangesView.vue'
import AgentsView from './views/AgentsView.vue'
import ContextView from './views/ContextView.vue'
import SettingsView from './views/SettingsView.vue'
import { useAgents } from './stores/agents'

const app = useApp()
const nav = useNav()
useTheme()
const items = computed(() => [
  { id: 'chat', label: 'Chat', icon: '💬' },
  { id: 'changes', label: 'Changes', icon: '±', count: app.changes.length },
  { id: 'agents', label: 'Agents', icon: '◫', count: useAgents().cards.filter(a => a.installed).length },
  { id: 'context', label: 'Context', icon: '▭', count: app.roots.length },
  { id: 'settings', label: 'Settings', icon: '⚙' },
])
onMounted(() => { void app.init(); addEventListener('keydown', keys) })
onUnmounted(() => removeEventListener('keydown', keys))
function keys(e: KeyboardEvent) {
  const mod = e.ctrlKey || e.metaKey
  if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); app.newSession() }
  if (mod && e.key.toLowerCase() === 'b') { e.preventDefault(); app.showSide = !app.showSide }
}
</script>

<template>
  <div class="shell">
    <AppHeader />
    <UnderlineNav :items="items" :model-value="nav.tab" label="Views" @update:model-value="nav.go($event as Tab)" />
    <main class="view">
      <ChatView v-if="nav.tab === 'chat'" />
      <ChangesView v-else-if="nav.tab === 'changes'" />
      <AgentsView v-else-if="nav.tab === 'agents'" />
      <ContextView v-else-if="nav.tab === 'context'" />
      <SettingsView v-else />
      <p v-if="app.error" class="err" role="alert">{{ app.error }} <button class="chip" @click="app.error = null">Dismiss</button></p>
    </main>
  </div>
</template>

<style scoped>
.shell { height: 100%; display: flex; flex-direction: column; }
.view { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--bg); }
.err { position: absolute; left: 16px; right: 16px; bottom: 12px; margin: 0; background: var(--del-bg); border: 1px solid var(--danger); border-radius: var(--radius); padding: 8px 12px; font-size: 13px; z-index: 30; }
</style>
