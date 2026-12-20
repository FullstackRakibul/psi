<script setup lang="ts">
import { onMounted, onUnmounted } from 'vue'
import { useApp } from './stores/app'
import Sidebar from './components/Sidebar.vue'
import HomeView from './components/HomeView.vue'
import SessionView from './components/SessionView.vue'
import TeamView from './components/TeamView.vue'
import CodePane from './components/CodePane.vue'
import RightPanel from './components/RightPanel.vue'
import ToolRail from './components/ToolRail.vue'
import AutomationsView from './components/AutomationsView.vue'
import CustomizationsView from './components/CustomizationsView.vue'
import GitView from './components/git/GitView.vue'

const app = useApp()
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
    <header class="title">
      <button class="ib" :class="{ on: app.showSide }" title="Sidebar (Ctrl+B)" @click="app.showSide = !app.showSide">☰</button>
      <span class="brand"><b>Ψ</b> psi-desktop</span>
      <button class="ws chip" title="Open a folder" @click="app.openFolder()">▭ {{ app.ws?.name ?? 'Open folder…' }}</button>
      <span v-if="!app.real" class="mockTag" title="Running in a browser with sample data">browser mock</span>
      <span class="grow" />
      <button class="ib" :class="{ on: app.showRight }" title="Changes and files" @click="app.showRight = !app.showRight">▦</button>
    </header>

    <div class="body" :class="{ noSide: !app.showSide, noRight: !app.showRight, noCode: !app.tabs.length }">
      <Sidebar v-if="app.showSide" />
      <main class="center">
        <HomeView v-if="app.view === 'home'" />
        <SessionView v-else-if="app.view === 'session'" />
        <TeamView v-else-if="app.view === 'team'" />
        <AutomationsView v-else-if="app.view === 'automations'" />
        <GitView v-else-if="app.view === 'git'" />
        <CustomizationsView v-else />
        <p v-if="app.error" class="err" role="alert">{{ app.error }} <button class="chip" @click="app.error = null">Dismiss</button></p>
      </main>
      <CodePane v-if="app.tabs.length" />
      <ToolRail />
      <RightPanel v-if="app.showRight" />
    </div>
  </div>
</template>

<style scoped>
.shell { height: 100%; display: flex; flex-direction: column; }
.title { height: 38px; display: flex; align-items: center; gap: 6px; padding: 0 8px; background: var(--side); border-bottom: 1px solid var(--line); flex: none; }
.brand { font-weight: 600; font-size: 13px; color: var(--mut); margin-right: 6px; }
.brand b { color: var(--acc); font-size: 15px; }
.ws { border: 1px solid var(--line); background: var(--card); min-width: 180px; justify-content: flex-start; }
.mockTag { font-size: 11px; color: var(--warn); border: 1px solid var(--warn); border-radius: 99px; padding: 0 8px; }
.grow { flex: 1; }
.body { flex: 1; min-height: 0; display: grid; grid-template-columns: 270px minmax(380px, 1fr) minmax(0, 1fr) 40px 300px; }
.body.noCode { grid-template-columns: 270px minmax(380px, 1fr) 40px 300px; }
.body.noSide { grid-template-columns: minmax(380px, 1fr) minmax(0, 1fr) 40px 300px; }
.body.noSide.noCode { grid-template-columns: minmax(380px, 1fr) 40px 300px; }
.body.noRight { grid-template-columns: 270px minmax(380px, 1fr) minmax(0, 1fr) 40px; }
.body.noRight.noCode { grid-template-columns: 270px minmax(380px, 1fr) 40px; }
.body.noSide.noRight { grid-template-columns: minmax(380px, 1fr) minmax(0, 1fr) 40px; }
.body.noSide.noRight.noCode { grid-template-columns: minmax(380px, 1fr) 40px; }
.center { position: relative; min-height: 0; display: flex; flex-direction: column; background: var(--bg); }
.err { position: absolute; left: 16px; right: 16px; bottom: 12px; margin: 0; background: color-mix(in srgb, var(--bad) 14%, var(--card)); border: 1px solid var(--bad); border-radius: 8px; padding: 8px 12px; font-size: 13px; z-index: 5; }
</style>
