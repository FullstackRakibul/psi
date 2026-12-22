<script setup lang="ts">
// Glass header: sidebar toggle · pencil · user / workspace · search · Light|Dark|System ·
// Oddity key · live panel toggle.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import { useTheme, type ThemeChoice } from '../stores/theme'
import { useSettings } from '../stores/settings'
import { useLayout } from '../stores/layout'
import Icon from '../components/ui/Icon.vue'

const app = useApp()
const nav = useNav()
const theme = useTheme()
const set = useSettings()
const layout = useLayout()
const q = ref('')
const open = ref(false)
const themes: { id: ThemeChoice; label: string }[] = [{ id: 'light', label: 'Light' }, { id: 'dark', label: 'Dark' }, { id: 'system', label: 'System' }]

/** Sessions and files whose name contains the query. */
const hits = computed(() => {
  const s = q.value.trim().toLowerCase()
  if (!s) return []
  const sessions = app.sessions.filter(x => x.title.toLowerCase().includes(s)).slice(0, 5).map(x => ({ key: 's' + x.id, label: x.title, kind: 'Session', go: () => app.openSession(x.id) }))
  const files = app.tree.filter(e => !e.isDir && !e.locked && e.rel.toLowerCase().includes(s)).slice(0, 7).map(e => ({ key: 'f' + e.path, label: app.shortPath(e.path), kind: 'File', go: () => { nav.go('pencil'); void app.openFile(e.path) } }))
  return [...sessions, ...files]
})
function pick(h: { go: () => unknown }) { h.go(); q.value = ''; open.value = false }
</script>

<template>
  <header class="hdr">
    <button class="ib" type="button" :class="{ on: layout.drawer }" :title="layout.narrow ? 'Sessions and folders' : layout.isRail ? 'Show the sidebar' : 'Fold the sidebar to icons'" aria-label="Toggle sidebar" :aria-expanded="layout.narrow ? layout.drawer : !layout.isRail" @click="layout.toggleRail()"><Icon name="side" :size="18" /></button>
    <img class="logo" src="/psi-pencil.png" alt="psi pencil" width="32" height="32" />
    <span class="crumb"><span class="muted user">{{ set.userName }}</span><span class="sep">/</span><button class="ws" type="button" title="Context folders" @click="nav.go('context')">{{ app.primary?.label ?? 'No folder' }}<span v-if="app.included.length > 1" class="more"> +{{ app.included.length - 1 }}</span></button></span>
    <span v-if="!app.real" class="mock" title="Running in a browser with sample data">Sample data</span>
    <div class="search" @focusout="open = false">
      <Icon name="search" :size="15" class="mag" />
      <input v-model="q" type="search" placeholder="Search sessions and files" aria-label="Search sessions and files" @focus="open = true" @input="open = true" @keydown.enter="hits[0] && pick(hits[0])" @keydown.esc="q = ''" />
      <div v-if="open && hits.length" class="hits" role="listbox">
        <button v-for="h in hits" :key="h.key" type="button" role="option" @mousedown.prevent="pick(h)"><span class="k">{{ h.kind }}</span>{{ h.label }}</button>
      </div>
    </div>
    <span class="grow" />
    <div class="seg" role="radiogroup" aria-label="Theme">
      <button v-for="t in themes" :key="t.id" type="button" role="radio" :aria-checked="theme.choice === t.id" :class="{ on: theme.choice === t.id }" @click="theme.set(t.id)">{{ t.label }}</button>
    </div>
    <button class="key" type="button" :class="{ ok: set.keyPrefix }" :title="set.keyPrefix ? 'Oddity key in the OS keychain' : 'Add your Oddity key in Settings'" @click="nav.go('settings')">
      <span class="dot" aria-hidden="true" /><span class="kt">{{ set.keyPrefix ?? 'No Oddity key' }}</span>
    </button>
    <button v-if="nav.tab === 'pencil'" class="ib" type="button" :class="{ on: layout.liveShown }" :title="layout.liveShown ? 'Hide the live panel' : 'Show the live panel'" aria-label="Toggle live panel" @click="layout.toggleLive()"><Icon name="live" :size="18" /></button>
  </header>
</template>

<style scoped>
.hdr { position: relative; z-index: 30; height: var(--header); display: flex; align-items: center; gap: 10px; padding: 0 12px; flex: none; background: var(--glass); backdrop-filter: saturate(180%) blur(20px); -webkit-backdrop-filter: saturate(180%) blur(20px); border-bottom: 1px solid var(--border); }
.logo { width: 32px; height: 32px; border-radius: 8px; flex: none; }
.crumb { font-size: 14px; white-space: nowrap; display: flex; align-items: center; gap: 4px; min-width: 0; }
.sep { color: var(--faint); }
.more { color: var(--muted); font-weight: 400; }
.ws { border: 0; background: transparent; font-weight: 600; padding: 2px 4px; border-radius: var(--radius); overflow: hidden; text-overflow: ellipsis; }
.ws:hover { background: var(--hover); }
.mock { font-size: 12px; color: var(--muted); border: 1px solid var(--border); border-radius: 99px; padding: 0 8px; white-space: nowrap; }
.search { position: relative; flex: 0 1 300px; margin-left: 6px; }
.search input { width: 100%; height: 32px; padding: 0 10px 0 30px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); }
.mag { position: absolute; left: 10px; top: 8.5px; color: var(--muted); }
.hits { position: absolute; top: 36px; left: 0; right: 0; z-index: 40; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); padding: 4px; }
.hits button { display: flex; gap: 8px; width: 100%; border: 0; background: transparent; text-align: left; padding: 6px 8px; border-radius: 6px; font-size: 13px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.hits button:hover { background: var(--hover); }
.k { color: var(--muted); font-size: 12px; width: 48px; flex: none; }
.grow { flex: 1; }
.seg { display: flex; padding: 2px; gap: 2px; border-radius: var(--radius); background: var(--inset); flex: none; }
.seg button { border: 0; background: transparent; padding: 0 12px; height: 28px; border-radius: 6px; font-size: 13px; color: var(--muted); }
.seg button.on { background: var(--bg); color: var(--fg); font-weight: 600; box-shadow: 0 1px 2px rgba(0, 0, 0, .12); }
.key { display: inline-flex; align-items: center; gap: 6px; height: 32px; padding: 0 10px; border: 1px solid var(--border); border-radius: 99px; background: var(--bg); font: 12px var(--mono); color: var(--muted); white-space: nowrap; max-width: 150px; }
.kt { overflow: hidden; text-overflow: ellipsis; }
.dot { width: 8px; height: 8px; border-radius: 50%; background: var(--faint); flex: none; }
.key.ok .dot { background: var(--primary); }
@media (max-width: 1100px) { .search { flex-basis: 200px; } .mock { display: none; } }
@media (max-width: 860px) { .search { display: none; } }
@media (max-width: 640px) { .user, .sep, .kt { display: none; } .key { padding: 0 10px; } .seg button { padding: 0 8px; } .hdr { gap: 6px; } }
</style>
