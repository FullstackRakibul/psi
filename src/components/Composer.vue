<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useApp } from '../stores/app'
import { useAgents } from '../stores/agents'
import { useSettings } from '../stores/settings'
import { useNav } from '../stores/nav'
import type { PermMode } from '../lib/types'
import AgentTile from './ui/AgentTile.vue'

const props = defineProps<{ home?: boolean; team?: boolean }>()
const app = useApp()
const ag = useAgents()
const set = useSettings()
const text = ref('')
/** The agent this message goes to, and whether psi-core says it can start. */
const agentIdNow = computed(() => props.home ? app.agentId : app.current?.agent ?? '')
const card = computed(() => ag.cards.find(c => c.id === agentIdNow.value) ?? null)
const ready = computed(() => ag.ready[agentIdNow.value] ?? null)
watch(agentIdNow, id => { if (id) void ag.check(id) }, { immediate: true })
watch(() => [app.included.map(r => r.id).join(), set.keyPrefix, set.oddity.model], () => { if (agentIdNow.value) void ag.check(agentIdNow.value) })
const box = ref<HTMLTextAreaElement | null>(null)
const mention = ref<string | null>(null)

const targetSid = computed(() => props.team ? app.team?.members[app.teamTarget]?.sessionId ?? null : app.currentId)
const busy = computed(() => !!(targetSid.value && app.running[targetSid.value]) && !props.home)
const files = computed(() => {
  if (mention.value === null) return []
  const q = mention.value.toLowerCase()
  return app.tree.filter(e => !e.isDir && !e.locked && app.shortPath(e.path).toLowerCase().includes(q)).slice(0, 6)
})

function onInput() {
  const el = box.value; if (!el) return
  el.style.height = 'auto'; el.style.height = Math.min(el.scrollHeight, 200) + 'px'
  const m = el.value.slice(0, el.selectionStart).match(/@([\w./:-]*)$/)
  mention.value = m ? m[1] : null
}
function pick(path: string) {
  const el = box.value!; const pos = el.selectionStart
  const before = el.value.slice(0, pos).replace(/@([\w./:-]*)$/, '@' + path + ' ')
  text.value = before + el.value.slice(pos); mention.value = null
  void nextTick(() => { el.focus(); el.selectionStart = el.selectionEnd = before.length })
}
function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') mention.value = null
  if (e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault()
    if (files.value.length) pick(files.value[0].path); else submit()
  }
}
function submit() {
  if (busy.value || (!text.value.trim() && !card.value?.terminal)) return
  if (props.home && card.value?.terminal) { void app.send(text.value || card.value.name); text.value = ''; return }
  const t = text.value; text.value = ''; mention.value = null
  void nextTick(onInput)
  void (props.team ? app.sendTeam(t) : app.send(t))
}
function attach() { text.value += (text.value && !text.value.endsWith(' ') ? ' ' : '') + '@'; void nextTick(() => { box.value?.focus(); onInput() }) }
watch(() => app.draftAppend, d => {
  if (!d) return
  text.value += (text.value && !text.value.endsWith(' ') ? ' ' : '') + d
  app.draftAppend = null
  void nextTick(() => { box.value?.focus(); onInput() })
})
const perms: [PermMode, string][] = [['ask', 'Review writes'], ['auto', 'Auto-approve edits'], ['read', 'Read only']]
</script>

<template>
  <div class="wrap">
    <div v-if="home" class="target">
      <button class="chip" title="Where the agent runs">🖥 This computer</button>
      <button v-if="!app.roots.length" class="chip" @click="app.addFolder()">▭ Add folder ›</button>
    </div>
    <div v-if="app.roots.length" class="folders" aria-label="Folders the agent may use">
      <button v-for="r in app.roots" :key="r.id" class="fchip" :class="{ off: !r.included }" :aria-pressed="r.included"
        :title="(r.included ? 'Included — click to exclude: ' : 'Excluded — click to include: ') + r.path + (r.readOnly ? ' (read-only)' : '')" @click="app.updateFolder(r.id, { included: !r.included })">
        <span aria-hidden="true">{{ r.included ? '▣' : '▢' }}</span>{{ r.label }}<span v-if="r.role" class="role">{{ r.role }}</span><span v-if="r.readOnly" class="role">read-only</span>
      </button>
    </div>
    <form class="box" @submit.prevent="submit">
      <div v-if="files.length" class="mention" role="listbox">
        <button v-for="f in files" :key="f.path" type="button" :title="f.path" @click="pick(f.path)">@{{ app.shortPath(f.path) }}</button>
      </div>
      <textarea ref="box" v-model="text" rows="2" :placeholder="home ? 'Pitch your idea' : team ? 'Message the team, or type @ to attach a file' : 'Reply, or type @ to attach a file'" aria-label="Message" :disabled="!app.primary" @input="onInput" @keydown="onKey" />
      <div class="row">
        <button type="button" class="ib" title="Attach a file (@)" @click="attach">＋</button>
        <label v-if="home" class="pick" :title="card?.description">
          <AgentTile :name="card?.name ?? '?'" :size="28" />
          <select :value="app.agentId" aria-label="Agent" @change="app.setAgent(($event.target as HTMLSelectElement).value)">
            <option v-if="!card" :value="app.agentId" disabled>Pick an agent</option>
            <option v-for="a in ag.pickable" :key="a.id" :value="a.id">{{ a.name }}{{ a.terminal ? ' · terminal' : '' }}</option>
          </select>
        </label>
        <select v-else-if="team && app.team" v-model="app.teamTarget" aria-label="Send to">
          <option v-for="(m, i) in app.team.members" :key="m.agentId" :value="i">To: {{ app.agentName(m.agentId) }}{{ m.role === 'leader' ? ' (leader)' : '' }}</option>
        </select>
        <span v-else class="dim agent">{{ app.agentName(app.current?.agent ?? '') }}</span>
        <select :value="app.perm" aria-label="Permission mode" @change="app.setPerm(($event.target as HTMLSelectElement).value as PermMode)">
          <option v-for="[v, l] in perms" :key="v" :value="v">{{ l }}</option>
        </select>
        <span class="grow" />
        <span class="dim key" :title="ready?.connection === 'oddity' ? 'Model calls go through Oddity' : 'The agent uses its own sign-in'">{{ ready?.connection === 'oddity' ? `Oddity · ${set.keyPrefix ?? 'no key'}` : 'Own sign-in' }}</span>
        <button type="button" class="ib" title="Voice input: planned (whisper.cpp)" disabled>🎙</button>
        <button v-if="busy" type="button" class="send stop" title="Stop" @click="app.cancel()">■</button>
        <button v-else-if="home && card?.terminal" type="submit" class="btn pri term" :disabled="!app.primary">Open terminal</button>
        <button v-else type="submit" class="send" :disabled="!text.trim() || !app.primary" title="Send (Enter)">↑</button>
      </div>
    </form>
    <p v-if="ready && !ready.ok" class="why" role="status"><b>{{ card?.name }} can't start yet:</b> {{ ready.reason }}
      <button class="chip" @click="useNav().go(ready.reason?.includes('Settings') ? 'settings' : ready.reason?.includes('Context') ? 'context' : 'agents')">Fix it</button></p>
  </div>
</template>

<style scoped>
.wrap { width: 100%; max-width: 900px; margin: 0 auto; }
.target { display: inline-flex; gap: 2px; background: var(--card); border: 1px solid var(--line); border-bottom: 0; border-radius: 10px 10px 0 0; padding: 4px 6px; margin-left: 14px; }
.box { position: relative; background: var(--card); border: 1px solid var(--line); border-radius: 12px; padding: 10px 12px 8px; }
.box:focus-within { border-color: color-mix(in srgb, var(--acc) 60%, var(--line)); }
textarea { width: 100%; border: 0; background: transparent; resize: none; outline: none; font-size: 15px; min-height: 44px; }
.row { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.row select { border: 0; background: transparent; color: var(--mut); font-size: 13px; }
.agent { font-size: 13px; padding: 0 6px; }
.grow { flex: 1; }
.key { font-size: 12px; }
.send { width: 30px; height: 30px; border-radius: 50%; border: 0; background: var(--ink); color: var(--bg); }
.send:disabled { opacity: .3; cursor: default; }
.send.stop { background: var(--bad); color: var(--on-accent); }
.mention { position: absolute; left: 8px; right: 8px; bottom: 100%; margin-bottom: 6px; background: var(--card); border: 1px solid var(--line); border-radius: 8px; padding: 4px; box-shadow: var(--shadow); z-index: 3; }
.mention button { display: block; width: 100%; text-align: left; border: 0; background: transparent; padding: 6px 8px; border-radius: 5px; font: 12.5px var(--mono); }
.mention button:hover, .mention button:first-child { background: var(--el); }
.pick { display: inline-flex; align-items: center; gap: 8px; padding: 2px 8px 2px 2px; border: 1px solid var(--border); border-radius: var(--radius); }
.row .pick select { color: var(--fg); font-size: 14px; font-weight: 600; }
.term { min-height: 30px; padding: 0 12px; }
.why { margin: 6px 4px 0; font-size: 13px; color: var(--attention); display: flex; gap: 6px; align-items: baseline; flex-wrap: wrap; }
.why b { color: var(--fg); }
.folders { display: flex; flex-wrap: wrap; gap: 6px; margin: 0 0 6px; }
.fchip { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border: 1px solid var(--border); border-radius: 99px; background: var(--bg); font-size: 12px; color: var(--fg); }
.fchip:hover { background: var(--hover); }
.fchip.off { color: var(--faint); border-style: dashed; text-decoration: line-through; }
.fchip .role { color: var(--muted); font-size: 11px; }
</style>
