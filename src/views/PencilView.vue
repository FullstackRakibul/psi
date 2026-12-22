<script setup lang="ts">
// Pencil: the conversation in the middle, an open file or diff beside it, and
// Files / Browser on demand. Sessions, folders and teams live in the app sidebar.
import { defineAsyncComponent } from 'vue'
import { useApp } from '../stores/app'
import { useTerm } from '../stores/term'
import HomeView from '../components/HomeView.vue'
import SessionView from '../components/SessionView.vue'
import TeamView from '../components/TeamView.vue'
import CodePane from '../components/CodePane.vue'
import RightPanel from '../components/RightPanel.vue'
import Icon from '../components/ui/Icon.vue'
// xterm.js is loaded only when a terminal-mode agent is opened.
const TermPane = defineAsyncComponent(() => import('../components/TermPane.vue'))

const app = useApp()
const term = useTerm()
function toggle(t: 'files' | 'browser') {
  if (app.showRight && app.right === t) app.showRight = false
  else app.setRight(t)
}
</script>

<template>
  <div class="pencil">
    <section class="conv">
      <div class="tools">
        <button class="ib" :class="{ on: app.showRight && app.right === 'files' }" title="Files" aria-label="Files" @click="toggle('files')"><Icon name="file" :size="18" /></button>
        <button class="ib" :class="{ on: app.showRight && app.right === 'browser' }" title="Browser preview" aria-label="Browser preview" @click="toggle('browser')"><Icon name="layout" :size="18" /></button>
      </div>
      <TermPane v-if="term.agentId" :key="term.agentId" />
      <HomeView v-else-if="app.view === 'home'" />
      <SessionView v-else-if="app.view === 'session'" />
      <TeamView v-else />
    </section>
    <CodePane v-if="app.tabs.length" class="code" />
    <RightPanel v-if="app.showRight" class="files" />
  </div>
</template>

<style scoped>
.pencil { position: relative; flex: 1; min-height: 0; display: flex; }
.conv { flex: 1 1 420px; min-width: 320px; display: flex; flex-direction: column; min-height: 0; position: relative; }
.tools { position: absolute; top: 6px; right: 8px; display: flex; gap: 2px; z-index: 3; }
.code { flex: 1 1 0; min-width: 0; }
.files { width: 300px; flex: none; }
@media (max-width: 980px) { .code, .files { position: absolute; inset: 0 0 0 auto; width: min(560px, 100%); z-index: 6; } }
</style>
