<script setup lang="ts">
// Staged review: the agent's writes wait in Rust's staging area. Approve saves
// them through the guard; Request changes keeps them and sends a note; Deny
// throws them away and stops the turn. Files the agent changed with its own
// tools (not through psi) show as "Written outside review", with Revert.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useStaged } from '../stores/staged'
import type { DiffLine } from '../lib/types'
import Button from './ui/Button.vue'

const props = defineProps<{ sessionId: string }>()
const app = useApp()
const staged = useStaged()
const list = computed(() => staged.files[props.sessionId] ?? [])
const outside = computed(() => staged.outside[props.sessionId] ?? [])
const STATUS = { A: 'new', M: 'changed', D: 'deleted' } as const
async function revert(path: string) {
  try { await staged.revert(props.sessionId, path) } catch (e) { app.error = String(e) }
  await app.afterSave()
}
const total = computed(() => list.value.reduce((t, f) => ({ a: t.a + f.added, d: t.d + f.deleted }), { a: 0, d: 0 }))
const folders = computed(() => [...new Set(list.value.map(f => app.rootOf(f.path)?.label).filter(Boolean))])
const open = ref<Record<string, DiffLine[] | string>>({})
const asking = ref(false)
const note = ref('')

async function toggle(path: string) {
  if (open.value[path]) { delete open.value[path]; return }
  try { open.value[path] = (await staged.diff(props.sessionId, path)).filter(l => l.kind !== ' ') } catch (e) { open.value[path] = String(e) }
}
async function approve() {
  try { await staged.approve(props.sessionId) } catch (e) { app.error = String(e) }
  open.value = {}
  await app.afterSave()
}
async function requestChanges() {
  const text = note.value.trim(); if (!text) return
  asking.value = false; note.value = ''
  await app.sendNote(props.sessionId, text)
}
async function deny() {
  await staged.discard(props.sessionId)
  open.value = {}
  if (app.running[props.sessionId]) await app.cancel()
}
</script>

<template>
  <div v-if="outside.length" class="q out" role="region" aria-label="Written outside review">
    <div class="k warn">Written outside review</div>
    <p class="sum">The agent changed {{ outside.length === 1 ? 'this file' : 'these files' }} with its own tools, not through psi. Edit cards stay on until it writes only through psi.</p>
    <div v-for="f in outside" :key="f.path" class="orow">
      <b class="st">{{ f.status }}</b><code>{{ app.shortPath(f.path) }}</code><span class="muted">{{ STATUS[f.status] }}</span><span class="grow" />
      <Button size="sm" :disabled="!f.revertable || staged.busy[sessionId]" :title="f.revertable ? 'Put the file back the way it was before the turn' : 'This folder is not tracked by git: track it in Changes to make Revert possible'" @click="revert(f.path)">Revert</Button>
    </div>
    <div class="act"><Button size="sm" variant="invisible" :disabled="staged.busy[sessionId]" @click="staged.keep(sessionId)">Keep as is</Button></div>
  </div>
  <div v-if="list.length" class="q" role="region" aria-label="Staged changes">
    <div class="k">Staged · not saved yet</div>
    <p class="sum">{{ list.length }} file{{ list.length > 1 ? 's' : '' }} <span class="plus">+{{ total.a }}</span> <span class="minus">−{{ total.d }}</span><template v-if="folders.length"> · {{ folders.join(', ') }}</template></p>
    <div v-for="f in list" :key="f.path" class="diff">
      <button class="dh" :aria-expanded="!!open[f.path]" @click="toggle(f.path)">
        <b class="st">{{ f.status }}</b><code>{{ app.shortPath(f.path) }}</code><span class="plus">+{{ f.added }}</span><span class="minus">−{{ f.deleted }}</span><span class="grow" />{{ open[f.path] ? '▾' : '▸' }}
      </button>
      <p v-if="typeof open[f.path] === 'string'" class="err">{{ open[f.path] }}</p>
      <div v-else-if="open[f.path]" class="lines">
        <div v-for="(l, i) in (open[f.path] as DiffLine[])" :key="i" class="l" :class="l.kind === '+' ? 'a' : 'd'"><i>{{ l.kind === '+' ? '+' : '−' }}</i>{{ l.text }}</div>
      </div>
    </div>
    <div v-if="asking" class="ask">
      <textarea v-model="note" rows="3" placeholder="What should the agent change? The staged files stay; this is sent as your next message." aria-label="Requested changes" />
      <div class="act">
        <Button size="sm" variant="primary" :disabled="!note.trim()" @click="requestChanges">Send request</Button>
        <Button size="sm" variant="invisible" @click="asking = false">Back</Button>
      </div>
    </div>
    <div v-else class="act">
      <Button size="sm" variant="primary" :disabled="staged.busy[sessionId]" @click="approve">Approve and save</Button>
      <Button size="sm" :disabled="staged.busy[sessionId]" @click="asking = true">Request changes</Button>
      <Button size="sm" variant="danger" :disabled="staged.busy[sessionId]" @click="deny">Deny</Button>
    </div>
  </div>
</template>

<style scoped>
.q { border: 1px solid var(--brand); background: var(--bg); border-radius: var(--radius-lg); padding: 12px 14px; box-shadow: var(--shadow); }
.k { font-size: 12px; font-weight: 600; color: var(--accent); text-transform: uppercase; letter-spacing: .04em; }
.sum { margin: 4px 0 10px; font-size: 13px; color: var(--muted); }
.diff { border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; margin-bottom: 8px; }
.dh { display: flex; gap: 8px; align-items: center; width: 100%; text-align: left; border: 0; background: var(--subtle); padding: 6px 10px; font-size: 12.5px; color: var(--fg); }
.dh code { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.st { font: 600 11px var(--mono); color: var(--muted); }
.grow { flex: 1; }
.lines { max-height: 260px; overflow: auto; font: 12px/1.6 var(--mono); border-top: 1px solid var(--border); }
.l { white-space: pre; padding: 0 10px; }
.l i { font-style: normal; display: inline-block; width: 16px; }
.l.a { background: var(--add-bg); } .l.a i { color: var(--primary); }
.l.d { background: var(--del-bg); } .l.d i { color: var(--danger); }
.out { border-color: var(--attention); }
.k.warn { color: var(--attention); }
.orow { display: flex; gap: 8px; align-items: center; padding: 4px 0; font-size: 12.5px; min-width: 0; }
.orow code { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.muted { color: var(--muted); }
.err { margin: 0; padding: 6px 10px; font-size: 12.5px; color: var(--danger); }
.act { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
.ask { display: grid; gap: 8px; }
textarea { width: 100%; box-sizing: border-box; resize: vertical; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); padding: 8px; font: inherit; }
</style>
