<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { OpenTarget } from '../lib/api'
import { useApp } from '../stores/app'

const app = useApp()
const q = ref('')
const open = ref(new Set<string>(['src']))
const url = ref('http://localhost:5173')
const frame = ref(url.value)

const changed = computed(() => new Map(app.changes.map(c => [c.path, c.status])))
const rows = computed(() => {
  if (q.value) return app.tree.filter(e => !e.isDir && e.path.toLowerCase().includes(q.value.toLowerCase())).map(e => ({ ...e, depth: 0, label: e.path }))
  return app.tree
    .filter(e => { const parts = e.path.split('/'); return parts.slice(0, -1).every((_, i) => open.value.has(parts.slice(0, i + 1).join('/'))) })
    .sort((a, b) => {
      const pa = a.path.split('/'), pb = b.path.split('/')
      for (let i = 0; i < Math.min(pa.length, pb.length); i++) {
        if (pa[i] !== pb[i]) {
          const da = i < pa.length - 1 || a.isDir, db = i < pb.length - 1 || b.isDir
          return da !== db ? (da ? -1 : 1) : pa[i].localeCompare(pb[i])
        }
      }
      return pa.length - pb.length
    })
    .map(e => ({ ...e, depth: e.path.split('/').length - 1, label: e.path.split('/').pop()! }))
})
// ----- file context menu and "Open in" menu -----
const menu = ref<{ x: number; y: number; path: string; isDir: boolean; locked: boolean } | null>(null)
const openMenu = ref(false)
const renaming = ref<string | null>(null)
const newName = ref('')
const confirmDel = ref<string | null>(null)
const copied = ref('')
function showMenu(ev: MouseEvent, e: { path: string; isDir: boolean; locked: boolean }) {
  menu.value = { x: Math.min(ev.clientX, innerWidth - 220), y: Math.min(ev.clientY, innerHeight - 260), ...e }
}
const close = () => { menu.value = null; openMenu.value = false }
onMounted(() => addEventListener('click', close))
onUnmounted(() => removeEventListener('click', close))
async function copy(text: string) { try { await navigator.clipboard.writeText(text); copied.value = 'Copied' } catch { copied.value = text } setTimeout(() => (copied.value = ''), 1500) }
const abs = (p: string) => (app.ws?.root ?? '').replace(/[\\/]$/, '') + '/' + p
function startRename(p: string) { renaming.value = p; newName.value = p.split('/').pop() ?? p }
async function doRename() {
  const p = renaming.value; renaming.value = null; if (!p || !newName.value.trim()) return
  const dir = p.split('/').slice(0, -1).join('/')
  await app.renamePath(p, (dir ? dir + '/' : '') + newName.value.trim())
}
const targets: { id: OpenTarget; label: string; icon: string }[] = [
  { id: 'vscode', label: 'VS Code', icon: '⌘' }, { id: 'terminal', label: 'Terminal', icon: '›_' },
  { id: 'explorer', label: 'File Explorer', icon: '▭' }, { id: 'browser', label: 'Browser', icon: '◍' },
]
function toggle(p: string) { const s = new Set(open.value); s.has(p) ? s.delete(p) : s.add(p); open.value = s }
const icon = (p: string) => p.endsWith('.vue') ? 'V' : p.endsWith('.rs') ? 'RS' : /\.(t|j)sx?$/.test(p) ? 'JS' : p.endsWith('.json') ? '{}' : p.endsWith('.md') ? 'MD' : '·'
</script>

<template>
  <aside class="right">
    <div class="tabs">
      <button :class="{ on: app.right === 'changes' }" @click="app.setRight('changes')">Changes<span v-if="app.changes.length" class="n">{{ app.changes.length }}</span></button>
      <button :class="{ on: app.right === 'files' }" @click="app.setRight('files')">Files</button>
      <button v-if="app.right === 'browser'" class="on">Browser</button>
      <button v-if="app.right === 'terminal'" class="on">Terminal</button>
      <span class="grow" />
      <div class="openin">
        <button class="ib" :title="'Open folder in ' + targets.find(t => t.id === app.openWith)?.label" @click.stop="app.openIn(app.openWith)">{{ targets.find(t => t.id === app.openWith)?.icon }}</button>
        <button class="ib caret" aria-label="Open in…" @click.stop="openMenu = !openMenu">⌄</button>
        <div v-if="openMenu" class="menu drop" role="menu" @click.stop>
          <button v-for="t in targets" :key="t.id" role="menuitem" @click="app.openIn(t.id); openMenu = false"><span class="mi">{{ t.icon }}</span>{{ t.label }}<span v-if="t.id === app.openWith" class="ck">✓</span></button>
        </div>
      </div>
      <button class="ib" title="Refresh" @click="app.refreshChanges()">↻</button>
    </div>

    <div v-if="app.right === 'changes'" class="body scroll">
      <div v-if="app.ws && !app.ws.tracked" class="empty">
        <p>Not a version-controlled folder.</p>
        <p class="dim">Track changes to see every agent edit as a diff you can revert.</p>
        <button class="btn pri" @click="app.track()">Track changes</button>
      </div>
      <p v-else-if="!app.changes.length" class="empty dim">No changes since the last commit.</p>
      <div v-for="c in app.changes" :key="c.path" class="chg">
        <button class="o" @click="app.openFile(c.path, 'diff')"><span class="st" :class="c.status">{{ c.status }}</span><span class="p"><b>{{ c.path.split('/').pop() }}</b> <span class="dim">{{ c.path.split('/').slice(0, -1).join('/') }}</span></span><span class="plus">+{{ c.added }}</span><span class="minus">−{{ c.deleted }}</span></button>
        <div class="acts"><button class="chip" @click="app.openFile(c.path, 'diff')">Diff</button><button class="chip" @click="app.openFile(c.path)">Open</button><button class="chip" @click="app.revert(c.path)">Revert</button></div>
      </div>
    </div>

    <div v-else-if="app.right === 'files'" class="body files">
      <input v-model="q" class="search" placeholder="Search files by name" aria-label="Search files" />
      <div class="scroll tree">
        <button v-if="app.ws" class="node root" @click="app.openFolder()">▾ {{ app.ws.name }}</button>
        <button v-for="e in rows" :key="e.path" class="node" :class="{ locked: e.locked }" :style="{ paddingLeft: 10 + e.depth * 14 + 'px' }"
          :title="e.locked ? 'Hidden from agents' : e.path" @click="e.isDir ? toggle(e.path) : app.openFile(e.path)" @contextmenu.prevent.stop="showMenu($event, e)">
          <span class="car">{{ e.isDir ? (open.has(e.path) ? '▾' : '▸') : '' }}</span>
          <span class="fi">{{ e.isDir ? '▭' : e.locked ? '🔒' : icon(e.path) }}</span>
          <input v-if="renaming === e.path" v-model="newName" class="ren" aria-label="New name" @click.stop @keydown.enter.prevent="doRename" @keydown.esc="renaming = null" @blur="doRename" />
          <template v-else>{{ e.label }}</template>
          <span v-if="changed.get(e.path)" class="mk" :class="changed.get(e.path)">{{ changed.get(e.path) }}</span>
        </button>
      </div>
    </div>

    <div v-else-if="app.right === 'browser'" class="body browser">
      <form class="urlbar" @submit.prevent="frame = url"><input v-model="url" aria-label="Preview URL" /><button class="chip">Go</button></form>
      <iframe :src="frame" title="Preview" />
    </div>

    <div v-else class="body empty dim">
      <p>Terminal arrives in phase 6 (portable-pty).</p>
      <p>Until then, agents run commands themselves and show the output in their steps.</p>
    </div>
    <div v-if="menu" class="menu" role="menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }" @click.stop>
      <button role="menuitem" :disabled="menu.locked || menu.isDir" @click="app.addToChat(menu.path); close()">Add to chat</button>
      <hr />
      <button role="menuitem" @click="app.openIn('reveal', menu.locked ? undefined : menu.path); close()">Show in folder</button>
      <button role="menuitem" @click="copy(menu.path); close()">Copy relative path</button>
      <button role="menuitem" @click="copy(abs(menu.path)); close()">Copy absolute path</button>
      <hr />
      <button role="menuitem" :disabled="menu.locked" @click="startRename(menu.path); close()">Rename</button>
      <button role="menuitem" class="danger" :disabled="menu.locked" @click="confirmDel = menu.path; close()">Delete</button>
    </div>
    <div v-if="confirmDel" class="confirm" role="alertdialog" aria-label="Confirm delete">
      <p>Delete <b>{{ confirmDel }}</b>? {{ app.ws?.tracked ? 'You can get it back from Changes → Revert.' : 'This folder is not tracked, so this cannot be undone.' }}</p>
      <div><button class="btn" @click="confirmDel = null">Cancel</button><button class="btn danger" @click="app.deletePath(confirmDel!); confirmDel = null">Delete</button></div>
    </div>
    <p v-if="copied" class="toast">{{ copied }}</p>

  </aside>
</template>

<style scoped>
.right { position: relative; background: var(--side); display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); }
.tabs { display: flex; align-items: center; gap: 2px; padding: 6px; border-bottom: 1px solid var(--line); }
.tabs > button:not(.ib) { border: 0; background: transparent; color: var(--mut); padding: 5px 10px; border-radius: 6px; font-weight: 500; }
.tabs > button.on { background: var(--el2); color: var(--ink); }
.tabs .ib { margin-left: auto; }
.n { background: var(--star); color: #fff; border-radius: 99px; font-size: 10px; padding: 0 5px; margin-left: 4px; }
.body { flex: 1; min-height: 0; }
.empty { padding: 14px; font-size: 13px; }
.empty p { margin: 0 0 8px; }
.chg { border: 1px solid var(--line); border-radius: 8px; background: var(--card); margin: 8px; }
.o { display: flex; gap: 6px; width: 100%; border: 0; background: transparent; padding: 8px 10px; text-align: left; font-size: 13px; align-items: baseline; }
.o .p { flex: 1; overflow-wrap: anywhere; }
.st { font: 700 11px var(--mono); } .st.M, .mk.M { color: var(--warn); } .st.A, .mk.A { color: var(--ok); } .st.D, .mk.D { color: var(--bad); }
.acts { display: flex; gap: 2px; padding: 0 6px 6px; }
.files { display: flex; flex-direction: column; }
.search { margin: 8px; background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 6px 8px; }
.tree { flex: 1; padding-bottom: 10px; }
.node { display: flex; align-items: center; gap: 6px; width: 100%; border: 0; background: transparent; text-align: left; padding: 3px 8px; font-size: 13px; white-space: nowrap; min-height: 26px; }
.node:hover { background: var(--el); }
.node.root { font-weight: 600; }
.node.locked { color: var(--dim); }
.car { width: 10px; color: var(--dim); font-size: 10px; }
.fi { width: 18px; font: 700 9px var(--mono); color: var(--acc); text-align: center; }
.mk { margin-left: auto; font: 700 11px var(--mono); }
.browser { display: flex; flex-direction: column; }
.urlbar { display: flex; gap: 4px; padding: 6px; }
.urlbar input { flex: 1; background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 4px 8px; font-size: 12px; }
iframe { flex: 1; border: 0; background: #fff; }
.grow { flex: 1; }
.openin { position: relative; display: flex; }
.caret { width: 18px; }
.menu { position: fixed; z-index: 50; min-width: 200px; background: var(--card); border: 1px solid var(--line); border-radius: 8px; padding: 4px; box-shadow: 0 10px 30px rgba(0,0,0,.35); }
.menu.drop { position: absolute; top: 34px; right: 0; }
.menu button { display: flex; align-items: center; gap: 8px; width: 100%; border: 0; background: transparent; text-align: left; padding: 7px 10px; border-radius: 5px; font-size: 13px; }
.menu button:hover:not(:disabled) { background: var(--el); }
.menu button:disabled { opacity: .4; cursor: default; }
.menu .danger { color: var(--bad); }
.menu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
.mi { width: 18px; text-align: center; color: var(--mut); font-size: 12px; }
.ck { margin-left: auto; color: var(--acc); }
.ren { flex: 1; background: var(--card); border: 1px solid var(--acc); border-radius: 4px; padding: 1px 5px; font-size: 13px; }
.confirm { position: absolute; left: 8px; right: 8px; bottom: 8px; background: var(--card); border: 1px solid var(--bad); border-radius: 10px; padding: 12px; z-index: 6; font-size: 13px; }
.confirm p { margin: 0 0 10px; overflow-wrap: anywhere; }
.confirm div { display: flex; gap: 8px; justify-content: flex-end; }
.btn.danger { background: var(--bad); border-color: var(--bad); color: #fff; }
.toast { position: absolute; bottom: 10px; left: 50%; transform: translateX(-50%); background: var(--ink); color: var(--bg); padding: 4px 12px; border-radius: 99px; font-size: 12px; margin: 0; }
</style>
