<script setup lang="ts">
// Every git program run psi makes, newest last. Reads use git2 in-process and
// run no program; each write will appear here with its exit status and stderr.
import { ref } from 'vue'
import type { LogEntry } from '../../lib/types'

defineProps<{ entries: LogEntry[] }>()
const open = ref(false)
</script>

<template>
  <section class="log" :class="{ open }" aria-label="Command log">
    <button class="bar" :aria-expanded="open" @click="open = !open">
      <span class="car">{{ open ? '▾' : '▸' }}</span> Command log
      <code v-if="entries.length && !open" class="last dim">{{ entries[entries.length - 1].command }}</code>
      <span v-else-if="!entries.length" class="dim">· none yet</span>
    </button>
    <div v-if="open" class="list scroll">
      <p v-if="!entries.length" class="dim pad">Reading history, branches and diffs runs no git program. Every git command psi runs for you will be listed here.</p>
      <div v-for="(e, i) in entries" :key="i" class="e" :class="{ bad: !e.ok }">
        <span class="t dim">{{ new Date(e.time).toLocaleTimeString() }}</span>
        <code>{{ e.command }}</code>
        <pre v-if="e.stderr" class="err">{{ e.stderr }}</pre>
      </div>
    </div>
  </section>
</template>

<style scoped>
.log { border-top: 1px solid var(--line); flex: none; display: flex; flex-direction: column; min-height: 0; }
.log.open { max-height: 40%; }
.bar { display: flex; gap: 6px; align-items: baseline; border: 0; background: transparent; padding: 6px 12px; text-align: left; font-size: 12px; font-weight: 600; color: var(--mut); white-space: nowrap; }
.bar:hover { color: var(--ink); }
.car { font-size: 10px; width: 10px; }
.last { font: 11px var(--mono); overflow: hidden; text-overflow: ellipsis; font-weight: 400; }
.list { padding: 0 12px 8px; font-size: 12px; }
.pad { margin: 0; }
.e { padding: 2px 0; display: flex; flex-wrap: wrap; gap: 0 8px; }
.e code { font-size: 11.5px; overflow-wrap: anywhere; }
.e.bad code { color: var(--bad); }
.t { font-size: 11px; }
.err { flex-basis: 100%; margin: 2px 0 0; font: 11px/1.4 var(--mono); color: var(--bad); white-space: pre-wrap; }
</style>
