<script setup lang="ts">
// Chat: sessions and included folders on the left, the conversation in the
// middle, an open file or diff beside it, and Files / Browser on demand.
import { useApp } from '../stores/app'
import Sidebar from '../components/Sidebar.vue'
import HomeView from '../components/HomeView.vue'
import SessionView from '../components/SessionView.vue'
import TeamView from '../components/TeamView.vue'
import CodePane from '../components/CodePane.vue'
import RightPanel from '../components/RightPanel.vue'

const app = useApp()
</script>

<template>
  <div class="chat" :class="{ noSide: !app.showSide }">
    <Sidebar v-if="app.showSide" />
    <section class="conv">
      <div class="tools">
        <button class="ib" :class="{ on: app.showSide }" title="Sessions (Ctrl+B)" aria-label="Toggle sessions" @click="app.showSide = !app.showSide">☰</button>
        <span class="grow" />
        <button class="ib" :class="{ on: app.showRight && app.right === 'files' }" title="Files" aria-label="Files" @click="app.showRight && app.right === 'files' ? (app.showRight = false) : app.setRight('files')">▤</button>
        <button class="ib" :class="{ on: app.showRight && app.right === 'browser' }" title="Browser preview" aria-label="Browser preview" @click="app.showRight && app.right === 'browser' ? (app.showRight = false) : app.setRight('browser')">◍</button>
      </div>
      <HomeView v-if="app.view === 'home'" />
      <SessionView v-else-if="app.view === 'session'" />
      <TeamView v-else />
    </section>
    <CodePane v-if="app.tabs.length" class="code" />
    <RightPanel v-if="app.showRight" class="files" />
  </div>
</template>

<style scoped>
.chat { flex: 1; min-height: 0; display: flex; }
.chat > :deep(.side) { width: 280px; flex: none; }
.conv { flex: 1 1 420px; min-width: 360px; display: flex; flex-direction: column; min-height: 0; position: relative; }
.tools { position: absolute; top: 6px; left: 8px; right: 8px; display: flex; z-index: 3; pointer-events: none; }
.tools .ib { pointer-events: auto; }
.grow { flex: 1; }
.code { flex: 1 1 0; min-width: 0; }
.files { width: 300px; flex: none; }
</style>
