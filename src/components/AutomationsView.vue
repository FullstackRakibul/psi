<script setup lang="ts">
import { ref } from 'vue'

// Phase 7: a Tokio timer in the Rust core starts these as new sessions.
// Until then this screen shows the plan and keeps your toggles locally.
const tasks = ref([
  { n: 'Morning brief', w: 'Weekdays 08:40', d: 'Yesterday’s changes, today’s tasks and tech news, with sources.', on: true },
  { n: 'Dependency check', w: 'Sundays 21:10', d: 'Runs npm outdated and opens a session with the safe updates.', on: true },
  { n: 'Weekly ledger summary', w: 'Fridays 17:20', d: 'Oddity spend and blocked calls per key.', on: false },
])
</script>

<template>
  <section class="pv scroll">
    <h2>Automations</h2>
    <p class="muted">Scheduled sessions that run while psi-desktop is open. Each run opens a new session you can review.</p>
    <div v-for="t in tasks" :key="t.n" class="row">
      <div><b>{{ t.n }}</b><span class="muted">{{ t.w }} · {{ t.d }}</span></div>
      <input v-model="t.on" type="checkbox" class="sw" :aria-label="t.n" />
    </div>
    <p class="dim">Scheduling is phase 7 in the plan; these toggles are a preview.</p>
  </section>
</template>

<style scoped>
.pv { flex: 1; padding: 24px; max-width: 860px; width: 100%; margin: 0 auto; }
h2 { margin: 0 0 4px; }
.row { display: flex; align-items: center; gap: 12px; border: 1px solid var(--line); background: var(--card); border-radius: 10px; padding: 12px 14px; margin: 10px 0; }
.row div { flex: 1; display: grid; }
.sw { appearance: none; width: 40px; height: 22px; border-radius: 99px; background: var(--el2); position: relative; cursor: pointer; }
.sw::after { content: ''; position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: var(--card); transition: left .15s; }
.sw:checked { background: var(--acc); } .sw:checked::after { left: 21px; }
</style>
