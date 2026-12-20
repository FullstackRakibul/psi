<script setup lang="ts">
import { useApp } from '../stores/app'

const app = useApp()
const tools = [
  { id: 'changes', icon: '±', label: 'Changes' },
  { id: 'files', icon: '▤', label: 'Files' },
  { id: 'browser', icon: '◍', label: 'Browser preview' },
  { id: 'terminal', icon: '›_', label: 'Terminal' },
] as const
</script>

<template>
  <nav class="rail" aria-label="Tools">
    <button class="ib git" :class="{ on: app.view === 'git' }" title="Git: graph, branches, commits" aria-label="Git" :aria-pressed="app.view === 'git'" @click="app.toggleGit()">⎇</button>
    <hr />
    <button v-for="t in tools" :key="t.id" class="ib" :class="{ on: app.showRight && app.right === t.id }" :title="t.label" :aria-label="t.label" @click="app.setRight(t.id)">
      {{ t.icon }}<span v-if="t.id === 'changes' && app.changes.length" class="n">{{ app.changes.length }}</span>
    </button>
  </nav>
</template>

<style scoped>
.rail { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 8px 0; border-left: 1px solid var(--line); background: var(--panel); }
.ib { position: relative; font-size: 13px; font-weight: 600; }
.git { font-size: 16px; font-weight: 400; }
hr { width: 20px; border: 0; border-top: 1px solid var(--line); margin: 2px 0; }
.n { position: absolute; top: -2px; right: -3px; background: var(--star); color: #fff; font-size: 10px; border-radius: 99px; padding: 0 4px; line-height: 15px; }
</style>
