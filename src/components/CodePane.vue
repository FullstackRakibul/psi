<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { EditorView, basicSetup } from 'codemirror'
import { keymap } from '@codemirror/view'
import { EditorState, type Extension } from '@codemirror/state'
import { javascript } from '@codemirror/lang-javascript'
import { html } from '@codemirror/lang-html'
import { json } from '@codemirror/lang-json'
import { markdown } from '@codemirror/lang-markdown'
import { rust } from '@codemirror/lang-rust'
import { vue } from '@codemirror/lang-vue'
import { oneDark } from '@codemirror/theme-one-dark'
import { useApp } from '../stores/app'
import { useTheme } from '../stores/theme'
import DiffView from './DiffView.vue'
import Md from './Md.vue'

const app = useApp()
const host = ref<HTMLElement | null>(null)
const view = shallowRef<EditorView | null>(null)
const tab = computed(() => app.tabs.find(t => t.id === app.activeTab) ?? null)
const theme = useTheme()

function lang(p: string): Extension {
  if (/\.(ts|tsx|js|jsx|mjs)$/.test(p)) return javascript({ typescript: /\.tsx?$/.test(p), jsx: /x$/.test(p) })
  if (p.endsWith('.vue')) return vue()
  if (p.endsWith('.html')) return html()
  if (p.endsWith('.json')) return json()
  if (p.endsWith('.rs')) return rust()
  if (p.endsWith('.md')) return markdown()
  return []
}

function mount() {
  view.value?.destroy(); view.value = null
  const t = tab.value
  if (!t || t.kind !== 'file' || !host.value) return
  const path = t.path
  view.value = new EditorView({
    parent: host.value,
    state: EditorState.create({
      doc: app.texts[path]?.text ?? '',
      extensions: [
        basicSetup, lang(path), theme.active === 'dark' ? oneDark : [],
        keymap.of([{ key: 'Mod-s', preventDefault: true, run: () => { void app.save(path); return true } }]),
        EditorView.updateListener.of(u => { if (u.docChanged) app.edit(path, u.state.doc.toString()) }),
        EditorView.theme({ '&': { height: '100%', fontSize: '13px' }, '.cm-scroller': { fontFamily: 'var(--mono)' } }),
      ],
    }),
  })
}
// The editor follows the app theme, not only the OS.
watch([() => app.activeTab, host, () => theme.active], mount, { flush: 'post' })
// An agent wrote the file while it is open and unedited: show the new text.
watch(() => tab.value && app.texts[tab.value.path]?.text, txt => {
  const v = view.value
  if (v && txt !== undefined && txt !== null && v.state.doc.toString() !== txt) v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: txt } })
})
onBeforeUnmount(() => view.value?.destroy())
const name = (p: string) => p.split('/').pop()
const short = (p: string) => app.shortPath(p)
const mode = ref<'source' | 'preview'>('source')
const previewable = computed(() => !!tab.value && tab.value.kind === 'file' && /\.(md|html?)$/.test(tab.value.path))
watch(() => app.activeTab, () => { mode.value = 'source' })
</script>

<template>
  <section class="pane">
    <div class="tabs" role="tablist">
      <div v-for="t in app.tabs" :key="t.id" class="tab" :class="{ on: t.id === app.activeTab }" role="tab" tabindex="0" @click="app.activeTab = t.id" @keydown.enter="app.activeTab = t.id">
        <span v-if="t.kind === 'diff'" class="kind">DIFF</span>{{ name(t.path) }}<span v-if="t.kind === 'file' && app.texts[t.path]?.dirty" class="dot">●</span>
        <button class="x" aria-label="Close tab" @click.stop="app.closeTab(t.id)">✕</button>
      </div>
    </div>
    <div v-if="tab" class="bar">
      <div v-if="previewable" class="seg"><button :class="{ on: mode === 'source' }" @click="mode = 'source'">Source</button><button :class="{ on: mode === 'preview' }" @click="mode = 'preview'">Preview</button></div>
      <span class="path dim" :title="tab.path">{{ short(tab.path) }}</span>
      <button v-if="tab.kind === 'file'" class="chip" :disabled="!app.texts[tab.path]?.dirty" @click="app.save(tab.path)">Save <kbd>Ctrl S</kbd></button>
      <button v-if="tab.kind === 'diff'" class="chip" @click="app.openFile(tab.path)">Open file</button>
    </div>
    <div v-show="tab?.kind === 'file' && mode === 'source'" ref="host" class="cm" />
    <div v-if="tab && previewable && mode === 'preview'" class="prev scroll">
      <Md v-if="tab.path.endsWith('.md')" :text="app.texts[tab.path]?.text ?? ''" />
      <iframe v-else sandbox="" :srcdoc="app.texts[tab.path]?.text ?? ''" title="HTML preview" />
    </div>
    <DiffView v-if="tab?.kind === 'diff'" :key="tab.id" :path="tab.path" />
  </section>
</template>

<style scoped>
.pane { display: flex; flex-direction: column; min-height: 0; border-left: 1px solid var(--line); background: var(--card); }
.tabs { display: flex; height: 36px; overflow-x: auto; border-bottom: 1px solid var(--line); flex: none; }
.tab { display: flex; align-items: center; gap: 6px; padding: 0 6px 0 12px; font-size: 13px; color: var(--mut); border-right: 1px solid var(--line); cursor: pointer; white-space: nowrap; border-bottom: 2px solid transparent; }
.tab.on { color: var(--ink); border-bottom-color: var(--acc); }
.kind { font-size: 10px; font-weight: 700; color: var(--star); }
.dot { color: var(--warn); }
.x { border: 0; background: transparent; color: var(--dim); border-radius: 4px; padding: 2px 5px; }
.bar { display: flex; align-items: center; gap: 6px; padding: 4px 10px; border-bottom: 1px solid var(--line); flex: none; }
.path { flex: 1; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.seg { display: flex; background: var(--el); border-radius: 6px; padding: 2px; }
.seg button { border: 0; background: transparent; color: var(--mut); padding: 2px 10px; border-radius: 5px; font-size: 12.5px; }
.seg button.on { background: var(--card); color: var(--ink); }
.prev { flex: 1; padding: 16px 20px; display: flex; flex-direction: column; }
.prev iframe { flex: 1; border: 1px solid var(--line); border-radius: 8px; background: #fff; }
.cm { flex: 1; min-height: 0; overflow: hidden; }
.cm :deep(.cm-editor) { height: 100%; }
</style>
