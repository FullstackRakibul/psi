<script setup lang="ts">
// Bottom-right pane: the selected commit (message, author, files) and the diff
// of one of its files, or the diff of a working-copy file picked in Changes.
import { computed } from 'vue'
import { ago } from '../../lib/diff'
import { useGit } from '../../stores/git'

const git = useGit()
const d = computed(() => (git.shown?.kind === 'commit' ? git.detail : null))
const body = computed(() => d.value?.message.split('\n').slice(1).join('\n').trim() ?? '')
const added = computed(() => git.diff.filter(l => l.kind === '+').length)
const deleted = computed(() => git.diff.filter(l => l.kind === '-').length)
const fmt = (s: number) => new Date(s * 1000).toLocaleString()
</script>

<template>
  <section class="detail" aria-label="Commit detail">
    <template v-if="d">
      <header class="meta">
        <h3>{{ d.commit.summary }}</h3>
        <pre v-if="body" class="body">{{ body }}</pre>
        <p class="line">
          <span :class="{ agent: d.commit.agent }">{{ d.commit.author }}</span>
          <span class="dim">&lt;{{ d.commit.email }}&gt;</span>
          <span class="dim" :title="fmt(d.commit.time)">· {{ ago(d.commit.time * 1000) }}</span>
          <code class="dim">· {{ d.commit.id.slice(0, 12) }}</code>
          <span v-if="d.commit.parents.length > 1" class="dim">· merge of {{ d.commit.parents.map(p => p.slice(0, 7)).join(' + ') }}</span>
          <span v-if="d.committer && d.committer !== d.commit.author" class="dim">· committed by {{ d.committer }}</span>
        </p>
      </header>
      <div class="split">
        <div class="files" role="listbox" aria-label="Files in this commit">
          <p v-if="!d.files.length" class="dim pad">No file changes.</p>
          <button v-for="f in d.files" :key="f.path" class="f" role="option" :aria-selected="git.shown?.kind === 'commit' && git.shown.path === f.path"
            :class="{ on: git.shown?.kind === 'commit' && git.shown.path === f.path }" :title="f.path" @click="git.showCommitFile(d.commit.id, f.path)">
            <span class="st" :class="'s' + f.status">{{ f.status }}</span><span class="p">{{ f.path }}</span>
            <span class="n"><span class="plus">+{{ f.added }}</span> <span class="minus">−{{ f.deleted }}</span></span>
          </button>
        </div>
        <div class="diff scroll">
          <p v-if="git.diffError" class="h minus">{{ git.diffError }}</p>
          <div v-for="(l, i) in git.diff" :key="i" class="l" :class="{ a: l.kind === '+', d: l.kind === '-' }">
            <span>{{ l.old ?? '' }}</span><span>{{ l.new ?? '' }}</span><i>{{ l.kind === ' ' ? '' : l.kind === '+' ? '+' : '−' }}</i><code>{{ l.text }}</code>
          </div>
        </div>
      </div>
    </template>
    <template v-else-if="git.shown?.kind === 'work'">
      <header class="meta row">
        <h3>{{ git.shown.path }}</h3>
        <span class="dim">Working copy vs HEAD · <span class="plus">+{{ added }}</span> <span class="minus">−{{ deleted }}</span></span>
      </header>
      <div class="diff scroll">
        <p v-if="git.diffError" class="h minus">{{ git.diffError }}</p>
        <div v-for="(l, i) in git.diff" :key="i" class="l" :class="{ a: l.kind === '+', d: l.kind === '-' }">
          <span>{{ l.old ?? '' }}</span><span>{{ l.new ?? '' }}</span><i>{{ l.kind === ' ' ? '' : l.kind === '+' ? '+' : '−' }}</i><code>{{ l.text }}</code>
        </div>
      </div>
    </template>
    <p v-else class="dim pad">Select a commit or a changed file.</p>
  </section>
</template>

<style scoped>
.detail { display: flex; flex-direction: column; min-height: 0; flex: 1; background: var(--bg); }
.meta { padding: 8px 12px 6px; border-bottom: 1px solid var(--line); flex: none; }
.meta.row { display: flex; gap: 10px; align-items: baseline; }
h3 { margin: 0; font-size: 14px; font-weight: 600; overflow-wrap: anywhere; }
.body { margin: 4px 0 0; font: 12.5px/1.5 var(--mono); white-space: pre-wrap; color: var(--mut); max-height: 96px; overflow: auto; }
.line { margin: 4px 0 0; font-size: 12px; display: flex; gap: 6px; flex-wrap: wrap; }
.agent { color: var(--star); }
.split { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(160px, 30%) 1fr; }
.files { overflow: auto; border-right: 1px solid var(--line); padding: 4px 0; }
.f { display: flex; gap: 6px; align-items: baseline; width: 100%; border: 0; background: transparent; text-align: left; padding: 3px 10px; font-size: 12.5px; white-space: nowrap; }
.f:hover { background: var(--el); }
.f.on { background: var(--el2); }
.f .p { flex: 1; overflow: hidden; text-overflow: ellipsis; direction: rtl; text-align: left; }
.n { font: 11px var(--mono); }
.st { font: 700 11px var(--mono); } .sM { color: var(--warn); } .sA { color: var(--ok); } .sD { color: var(--bad); }
.pad { padding: 12px; margin: 0; font-size: 13px; }
.diff { flex: 1; min-height: 0; font: 12.5px/1.6 var(--mono); padding-bottom: 12px; }
.h { font: 12px system-ui, sans-serif; padding: 8px 12px; margin: 0; }
.l { display: grid; grid-template-columns: 40px 40px 18px minmax(0, 1fr); white-space: pre; padding-right: 12px; }
.l > span { color: var(--dim); text-align: right; padding-right: 8px; user-select: none; }
.l i { font-style: normal; text-align: center; }
.l.a { background: var(--addbg); } .l.a i { color: var(--ok); }
.l.d { background: var(--delbg); } .l.d i { color: var(--bad); }
</style>
