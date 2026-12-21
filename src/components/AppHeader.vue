<script setup lang="ts">
// Header: Ψ · user / workspace · search · theme switch · Oddity key status.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import { useTheme, type ThemeChoice } from '../stores/theme'

const app = useApp()
const nav = useNav()
const theme = useTheme()
const q = ref('')
const open = ref(false)
const themes: { id: ThemeChoice; label: string }[] = [{ id: 'light', label: 'Light' }, { id: 'dracula', label: 'Dracula' }, { id: 'system', label: 'System' }]

/** Sessions and files whose name contains the query. */
const hits = computed(() => {
  const s = q.value.trim().toLowerCase()
  if (!s) return []
  const sessions = app.sessions.filter(x => x.title.toLowerCase().includes(s)).slice(0, 5).map(x => ({ key: 's' + x.id, label: x.title, kind: 'Chat', go: () => app.openSession(x.id) }))
  const files = app.tree.filter(e => !e.isDir && !e.locked && e.rel.toLowerCase().includes(s)).slice(0, 7).map(e => ({ key: 'f' + e.path, label: app.shortPath(e.path), kind: 'File', go: () => { nav.go('chat'); void app.openFile(e.path) } }))
  return [...sessions, ...files]
})
function pick(h: { go: () => unknown }) { h.go(); q.value = ''; open.value = false }
</script>

<template>
  <header class="hdr">
    <span class="logo" aria-hidden="true">Ψ</span>
    <span class="crumb"><span class="muted">{{ app.userName }}</span> <span class="sep">/</span> <button class="ws" title="Context folders" @click="nav.go('context')">{{ app.primary?.label ?? 'No folder' }}<span v-if="app.included.length > 1" class="more"> +{{ app.included.length - 1 }}</span></button></span>
    <span v-if="!app.real" class="mock" title="Running in a browser with sample data">browser mock</span>
    <div class="search" @focusout="open = false">
      <span class="mag" aria-hidden="true">⌕</span>
      <input v-model="q" type="search" placeholder="Search chats and files" aria-label="Search chats and files" @focus="open = true" @input="open = true" @keydown.enter="hits[0] && pick(hits[0])" @keydown.esc="q = ''" />
      <div v-if="open && hits.length" class="hits" role="listbox">
        <button v-for="h in hits" :key="h.key" role="option" @mousedown.prevent="pick(h)"><span class="k">{{ h.kind }}</span>{{ h.label }}</button>
      </div>
    </div>
    <span class="grow" />
    <div class="seg" role="radiogroup" aria-label="Theme">
      <button v-for="t in themes" :key="t.id" role="radio" :aria-checked="theme.choice === t.id" :class="{ on: theme.choice === t.id }" @click="theme.set(t.id)">{{ t.label }}</button>
    </div>
    <button class="key" :class="{ ok: app.keyPrefix }" :title="app.keyPrefix ? 'Oddity key in the OS keychain' : 'Add your Oddity key in Settings'" @click="nav.go('settings')">
      <span class="dot" aria-hidden="true" />{{ app.keyPrefix ?? 'No Oddity key' }}
    </button>
  </header>
</template>

<style scoped>
.hdr { height: 56px; display: flex; align-items: center; gap: 12px; padding: 0 16px; background: var(--subtle); border-bottom: 1px solid var(--border); flex: none; }
.logo { font-size: 32px; line-height: 1; color: var(--accent); font-weight: 700; width: 32px; text-align: center; }
.crumb { font-size: 14px; white-space: nowrap; display: flex; align-items: center; gap: 4px; }
.sep { color: var(--faint); }
.more { color: var(--muted); font-weight: 400; }
.ws { border: 0; background: transparent; font-weight: 600; padding: 2px 4px; border-radius: var(--radius); }
.ws:hover { background: var(--hover); }
.mock { font-size: 12px; color: var(--attention); border: 1px solid var(--attention); border-radius: 99px; padding: 0 8px; white-space: nowrap; }
.search { position: relative; flex: 0 1 320px; margin-left: 8px; }
.search input { width: 100%; height: 32px; padding: 0 10px 0 30px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); }
.mag { position: absolute; left: 10px; top: 5px; color: var(--muted); font-size: 15px; }
.hits { position: absolute; top: 36px; left: 0; right: 0; z-index: 40; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); padding: 4px; }
.hits button { display: flex; gap: 8px; width: 100%; border: 0; background: transparent; text-align: left; padding: 6px 8px; border-radius: 4px; font-size: 13px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.hits button:hover { background: var(--hover); }
.k { color: var(--muted); font-size: 12px; width: 32px; flex: none; }
.grow { flex: 1; }
.seg { display: flex; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; background: var(--bg); }
.seg button { border: 0; background: transparent; padding: 0 12px; height: 30px; font-size: 13px; color: var(--muted); }
.seg button + button { border-left: 1px solid var(--border); }
.seg button.on { background: var(--selected); color: var(--fg); font-weight: 600; }
.key { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 10px; border: 1px solid var(--border); border-radius: 99px; background: var(--bg); font: 12px var(--mono); color: var(--muted); white-space: nowrap; }
.dot { width: 8px; height: 8px; border-radius: 50%; background: var(--faint); }
.key.ok .dot { background: var(--primary); }
@media (max-width: 1100px) { .search { flex-basis: 200px; } .mock { display: none; } }
</style>
