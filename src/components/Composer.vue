<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { useApp } from '../stores/app'
import type { PermMode } from '../lib/types'

const props = defineProps<{ home?: boolean; team?: boolean }>()
const app = useApp()
const text = ref('')
const box = ref<HTMLTextAreaElement | null>(null)
const mention = ref<string | null>(null)

const targetSid = computed(() => props.team ? app.team?.members[app.teamTarget]?.sessionId ?? null : app.currentId)
const busy = computed(() => !!(targetSid.value && app.running[targetSid.value]) && !props.home)
const files = computed(() => {
  if (mention.value === null) return []
  const q = mention.value.toLowerCase()
  return app.tree.filter(e => !e.isDir && !e.locked && e.path.toLowerCase().includes(q)).slice(0, 6)
})

function onInput() {
  const el = box.value; if (!el) return
  el.style.height = 'auto'; el.style.height = Math.min(el.scrollHeight, 200) + 'px'
  const m = el.value.slice(0, el.selectionStart).match(/@([\w./-]*)$/)
  mention.value = m ? m[1] : null
}
function pick(path: string) {
  const el = box.value!; const pos = el.selectionStart
  const before = el.value.slice(0, pos).replace(/@([\w./-]*)$/, '@' + path + ' ')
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
  if (busy.value || !text.value.trim()) return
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
const perms: [PermMode, string][] = [['ask', 'Manual permissions'], ['auto', 'Auto-approve edits'], ['read', 'Read only']]
</script>

<template>
  <div class="wrap">
    <div v-if="home" class="target">
      <button class="chip" title="Where the agent runs">🖥 This computer</button>
      <button class="chip" title="Change folder" @click="app.openFolder()">▭ {{ app.ws?.name ?? 'Open folder' }} ›</button>
    </div>
    <form class="box" @submit.prevent="submit">
      <div v-if="files.length" class="mention" role="listbox">
        <button v-for="f in files" :key="f.path" type="button" @click="pick(f.path)">@{{ f.path }}</button>
      </div>
      <textarea ref="box" v-model="text" rows="2" :placeholder="home ? 'Pitch your idea' : team ? 'Message the team, or type @ to attach a file' : 'Reply, or type @ to attach a file'" aria-label="Message" :disabled="!app.ws" @input="onInput" @keydown="onKey" />
      <div class="row">
        <button type="button" class="ib" title="Attach a file (@)" @click="attach">＋</button>
        <select v-if="home" :value="app.agentId" aria-label="Agent" @change="app.setAgent(($event.target as HTMLSelectElement).value)">
          <option v-for="a in app.agents" :key="a.id" :value="a.id">{{ a.name }}</option>
        </select>
        <select v-else-if="team && app.team" v-model="app.teamTarget" aria-label="Send to">
          <option v-for="(m, i) in app.team.members" :key="m.agentId" :value="i">To: {{ app.agentName(m.agentId) }}{{ m.role === 'leader' ? ' (leader)' : '' }}</option>
        </select>
        <span v-else class="dim agent">{{ app.agentName(app.current?.agent ?? '') }}</span>
        <select :value="app.perm" aria-label="Permission mode" @change="app.setPerm(($event.target as HTMLSelectElement).value as PermMode)">
          <option v-for="[v, l] in perms" :key="v" :value="v">{{ l }}</option>
        </select>
        <span class="grow" />
        <span class="dim key" :title="app.keyPrefix ? 'Model calls go through Oddity' : 'Add your key in Customizations'">{{ app.keyPrefix ? `Oddity · ${app.keyPrefix}` : 'no Oddity key' }}</span>
        <button type="button" class="ib" title="Voice input: planned (whisper.cpp)" disabled>🎙</button>
        <button v-if="busy" type="button" class="send stop" title="Stop" @click="app.cancel()">■</button>
        <button v-else type="submit" class="send" :disabled="!text.trim() || !app.ws" title="Send (Enter)">↑</button>
      </div>
    </form>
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
.send.stop { background: var(--bad); color: #fff; }
.mention { position: absolute; left: 8px; right: 8px; bottom: 100%; margin-bottom: 6px; background: var(--card); border: 1px solid var(--line); border-radius: 8px; padding: 4px; box-shadow: 0 8px 24px rgba(0,0,0,.3); z-index: 3; }
.mention button { display: block; width: 100%; text-align: left; border: 0; background: transparent; padding: 6px 8px; border-radius: 5px; font: 12.5px var(--mono); }
.mention button:hover, .mention button:first-child { background: var(--el); }
</style>
