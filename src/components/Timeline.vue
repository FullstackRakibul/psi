<script setup lang="ts">
import { computed } from 'vue'
import { useApp } from '../stores/app'
import QuestionCard from './QuestionCard.vue'
import Md from './Md.vue'

const props = defineProps<{ sessionId: string; compact?: boolean }>()
const app = useApp()
const list = computed(() => app.items[props.sessionId] ?? [])
const dot: Record<string, string> = { completed: 'ok', failed: 'bad', in_progress: 'run', pending: 'wait' }
</script>

<template>
  <div class="col" :class="{ compact }">
    <template v-for="(it, i) in list" :key="i">
      <div v-if="it.t === 'user'" class="user">{{ it.text }}</div>
      <Md v-else-if="it.t === 'agent'" class="agent" :text="it.text" />
      <details v-else-if="it.t === 'thought'" class="thought"><summary>Thinking</summary>{{ it.text }}</details>
      <div v-else-if="it.t === 'steps'" class="steps">
        <button class="tog" :aria-expanded="it.open" @click="it.open = !it.open">☷ View steps · {{ it.steps.length }} {{ it.open ? '▾' : '▸' }}</button>
        <div v-if="it.open" class="list">
          <div v-for="s in it.steps" :key="s.id" class="step"><i :class="dot[s.status]" /><span>{{ s.title }}</span><code v-if="s.detail" class="where">{{ app.shortPath(s.detail) }}</code></div>
        </div>
      </div>
      <QuestionCard v-else-if="it.t === 'perm'" :item="it" />
      <p v-else-if="it.t === 'note'" class="note" :class="it.level">{{ it.text }}</p>
    </template>
    <p v-if="app.running[sessionId]" class="dim working">Working…</p>
    <p v-if="!list.length && compact" class="dim working">Ready. Send a message to this member.</p>
  </div>
</template>

<style scoped>
.col { max-width: 900px; margin: 0 auto; padding: 18px 18px 8px; display: flex; flex-direction: column; gap: 12px; }
.col.compact { padding: 12px; gap: 10px; }
.user { align-self: flex-end; background: var(--el2); border-radius: 12px; padding: 8px 12px; max-width: 85%; white-space: pre-wrap; }
.agent { font-size: 15px; line-height: 1.65; }
.compact .agent { font-size: 14px; }
.thought { color: var(--mut); font-size: 13px; }
.thought summary { cursor: pointer; color: var(--dim); }
.tog { border: 0; background: transparent; color: var(--acc); padding: 2px 0; font-size: 13.5px; }
.list { margin-top: 6px; background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 4px 6px; }
.step { display: flex; align-items: center; gap: 9px; padding: 6px; font-size: 13px; color: var(--mut); }
.step i { width: 7px; height: 7px; border-radius: 50%; background: var(--dim); flex: none; }
.where { font-size: 11.5px; color: var(--faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.step i.ok { background: var(--ok); } .step i.bad { background: var(--bad); } .step i.run { background: var(--star); animation: p 1s infinite; }
@keyframes p { 50% { opacity: .3; } }
.note { margin: 0; font-size: 13px; padding: 8px 10px; border-radius: 8px; background: var(--card); border: 1px solid var(--line); }
.note.warn { border-color: var(--warn); } .note.error { border-color: var(--bad); }
.working { font-size: 13px; margin: 0; }
</style>
