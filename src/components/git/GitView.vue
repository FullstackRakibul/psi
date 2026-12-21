<script setup lang="ts">
// The Git view: left column (Changes, Branches, Stash, command log), commit graph
// top right, commit detail and diff below it. Below 860 px wide it shows one
// pane at a time. Keys work only while no text field has focus.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useApp } from '../../stores/app'
import { useNav } from '../../stores/nav'
import { useGit, type Panel } from '../../stores/git'
import BranchList from './BranchList.vue'
import ChangesList from './ChangesList.vue'
import CommandLog from './CommandLog.vue'
import CommitDetail from './CommitDetail.vue'
import CommitGraph from './CommitGraph.vue'
import StashList from './StashList.vue'

const app = useApp()
const git = useGit()
const nav = useNav()
const root = ref<HTMLElement | null>(null)
const search = ref<HTMLInputElement | null>(null)
const narrow = ref(false)

const HINTS: Record<Panel, [string, string][]> = {
  files: [['j k', 'move'], ['↵', 'diff'], ['1–4', 'panels'], ['/', 'search']],
  branches: [['j k', 'move'], ['↵', 'show tip'], ['1–4', 'panels'], ['/', 'search']],
  commits: [['j k', 'move'], ['/', 'search'], ['esc', 'clear search'], ['1–4', 'panels']],
  stash: [['j k', 'move'], ['↵', 'show'], ['1–4', 'panels'], ['/', 'search']],
}
const hints = computed(() => HINTS[git.focus])
const matchCount = computed(() => git.matches?.size ?? 0)
const head = computed(() => git.refs?.head ?? (git.refs?.detached ? 'detached HEAD' : '—'))
const stateNote = computed(() => {
  const s = git.refs?.state
  return s && s !== 'clean' ? `A ${s} is in progress.` : ''
})

function typing(): boolean {
  const el = document.activeElement as HTMLElement | null
  return !!el && (el.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(el.tagName))
}

function focusPanel(p: Panel) {
  git.focus = p
  if (narrow.value) git.pane = p === 'commits' ? 'graph' : 'changes'
}

function move(delta: number) {
  if (git.focus === 'commits') { void git.step(delta); return }
  const len = git.focus === 'files' ? git.files.length : git.focus === 'branches' ? git.branchItems.length : git.refs?.stashes.length ?? 0
  if (!len) return
  const k = git.focus
  git.cursor[k] = Math.max(0, Math.min(len - 1, git.cursor[k] + delta))
  activate()
}

/** Show what the cursor is on: a file's diff, a branch tip, a stash. */
function activate() {
  if (git.focus === 'files') { const f = git.files[git.cursor.files]; if (f) void git.showWorkFile(f.path, f.staged) }
  else if (git.focus === 'branches') { const b = git.branchItems[git.cursor.branches]; if (b) void git.reveal(b.id) }
  else if (git.focus === 'stash') { const s = git.refs?.stashes[git.cursor.stash]; if (s) void git.select(s.id) }
}

function onKey(e: KeyboardEvent) {
  if (nav.tab !== 'changes' || nav.changesTab !== 'commits' || e.ctrlKey || e.metaKey || e.altKey) return
  if (typing()) {
    if (e.key === 'Escape' && document.activeElement === search.value) { git.query = ''; search.value?.blur() }
    return
  }
  const map: Record<string, () => void> = {
    '1': () => focusPanel('files'), '2': () => focusPanel('branches'), '3': () => focusPanel('commits'), '4': () => focusPanel('stash'),
    j: () => move(1), ArrowDown: () => move(1), k: () => move(-1), ArrowUp: () => move(-1),
    Enter: () => activate(),
    '/': () => { focusPanel('commits'); if (narrow.value) git.pane = 'graph'; requestAnimationFrame(() => search.value?.focus()) },
    Escape: () => { git.query = '' },
  }
  const f = map[e.key]
  if (f) { e.preventDefault(); f() }
}

let ro: ResizeObserver | null = null
onMounted(() => {
  void git.open()
  addEventListener('keydown', onKey)
  ro = new ResizeObserver(([en]) => { narrow.value = en.contentRect.width < 860 })
  if (root.value) ro.observe(root.value)
})
onUnmounted(() => { removeEventListener('keydown', onKey); ro?.disconnect() })
</script>

<template>
  <div ref="root" class="gv" :class="{ narrow, ['p-' + git.pane]: narrow }">
    <header class="bar">
      <select v-if="git.repos.length > 1" :value="git.root ?? ''" aria-label="Folder" class="repo" @change="git.setRoot(($event.target as HTMLSelectElement).value)">
        <option v-for="r in git.repos" :key="r.id" :value="r.id">{{ r.label }}</option>
      </select>
      <b v-else class="title">{{ git.repos[0]?.label ?? 'Git' }}</b>
      <span class="branch" title="Current branch"><span class="dot" />{{ head }}</span>
      <span v-if="stateNote" class="state">{{ stateNote }}</span>
      <span class="grow" />
      <nav v-if="narrow" class="seg" aria-label="Pane">
        <button :class="{ on: git.pane === 'changes' }" @click="git.pane = 'changes'">Changes</button>
        <button :class="{ on: git.pane === 'graph' }" @click="git.pane = 'graph'">Graph</button>
        <button :class="{ on: git.pane === 'diff' }" @click="git.pane = 'diff'">Diff</button>
      </nav>
      <button class="ib" title="Refresh" aria-label="Refresh" :disabled="git.loading" @click="git.refresh()">↻</button>
    </header>

    <div v-if="git.notRepo" class="empty">
      <p>No included folder is a git repository.</p>
      <p class="dim">Track changes on a folder creates one with a baseline commit, so the graph has something to show.</p>
      <button v-for="r in app.included" :key="r.id" class="btn pri" @click="app.track(r.id).then(() => git.refresh())">Track {{ r.label }}</button>
    </div>

    <div v-else class="main">
      <aside class="left" aria-label="Changes, branches and stash">
        <div class="lists">
          <section :class="{ act: git.focus === 'files' }">
            <h4 @click="focusPanel('files')"><kbd>1</kbd> Changes <span class="dim">{{ git.files.length || '' }}</span></h4>
            <ChangesList />
          </section>
          <section :class="{ act: git.focus === 'branches' }">
            <h4 @click="focusPanel('branches')"><kbd>2</kbd> Branches <span class="dim">{{ git.localBranches.length || '' }}</span></h4>
            <BranchList />
          </section>
          <section :class="{ act: git.focus === 'stash' }">
            <h4 @click="focusPanel('stash')"><kbd>4</kbd> Stash <span class="dim">{{ git.refs?.stashes.length || '' }}</span></h4>
            <StashList />
          </section>
        </div>
        <CommandLog :entries="git.log" />
      </aside>

      <section class="graphPane" :class="{ act: git.focus === 'commits' }" aria-label="Commit graph">
        <div class="tools">
          <kbd class="k3" @click="focusPanel('commits')">3</kbd>
          <input ref="search" v-model="git.query" class="search" type="search" placeholder="Search message, author or hash" aria-label="Search commits" />
          <span v-if="git.query" class="dim cnt">{{ matchCount }} of {{ git.commits.length }}{{ git.more ? '+' : '' }}</span>
          <select :value="git.all ? 'all' : 'current'" aria-label="Branches shown" @change="git.setAll(($event.target as HTMLSelectElement).value === 'all')">
            <option value="all">All branches</option>
            <option value="current">Current branch</option>
          </select>
        </div>
        <CommitGraph />
      </section>

      <section class="detailPane" aria-label="Details and diff"><CommitDetail /></section>
    </div>

    <p v-if="git.error" class="err" role="alert">{{ git.error }} <button class="chip" @click="git.error = null">Dismiss</button></p>
    <footer class="hint" aria-live="polite">
      <span v-for="[k, what] in hints" :key="k"><kbd>{{ k }}</kbd> {{ what }}</span>
    </footer>
  </div>
</template>

<style scoped>
.gv { position: relative; flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--bg); }
.bar { display: flex; align-items: center; gap: 10px; padding: 6px 10px; border-bottom: 1px solid var(--line); flex: none; }
.title { font-size: 14px; }
.repo { font-weight: 600; }
.branch { display: inline-flex; align-items: center; gap: 6px; font: 600 12px var(--mono); color: var(--mut); }
.dot { width: 8px; height: 8px; border-radius: 50%; background: var(--acc); }
.state { font-size: 12px; color: var(--warn); }
.grow { flex: 1; }
.seg { display: flex; background: var(--el); border-radius: 6px; padding: 2px; }
.seg button { border: 0; background: transparent; color: var(--mut); font-size: 12px; padding: 3px 10px; border-radius: 4px; }
.seg button.on { background: var(--card); color: var(--ink); }
.empty { padding: 24px; font-size: 13px; }
.empty p { margin: 0 0 8px; }

.main { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(220px, 280px) minmax(0, 1fr); grid-template-rows: minmax(0, 3fr) minmax(0, 2fr); }
.left { grid-row: 1 / 3; display: flex; flex-direction: column; min-height: 0; border-right: 1px solid var(--line); background: var(--side); }
.lists { flex: 1; min-height: 0; overflow: auto; }
.lists section { border-bottom: 1px solid var(--line); }
h4 { margin: 0; padding: 8px 12px 4px; font-size: 12px; font-weight: 600; display: flex; gap: 6px; align-items: center; cursor: pointer; color: var(--mut); }
section.act > h4 { color: var(--ink); }
section.act > h4 kbd, .graphPane.act .k3 { background: var(--acc); color: var(--on-accent); }
.graphPane { display: flex; flex-direction: column; min-height: 0; border-bottom: 1px solid var(--line); }
.tools { display: flex; gap: 8px; align-items: center; padding: 6px 10px; border-bottom: 1px solid var(--line); flex: none; }
.k3 { cursor: pointer; }
.search { flex: 1; max-width: 360px; background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 4px 8px; font-size: 13px; }
.cnt { font-size: 12px; white-space: nowrap; }
.detailPane { display: flex; min-height: 0; }

/* One pane at a time below 860 px. */
.narrow .main { grid-template-columns: minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); }
.narrow .left, .narrow .graphPane, .narrow .detailPane { display: none; grid-row: 1; }
.narrow.p-changes .left, .narrow.p-diff .detailPane { display: flex; }
.narrow.p-graph .graphPane { display: flex; }

.hint { display: flex; gap: 14px; flex-wrap: wrap; padding: 4px 10px; border-top: 1px solid var(--line); font-size: 11.5px; color: var(--mut); margin: 0; flex: none; background: var(--side); }
.err { position: absolute; left: 16px; right: 16px; bottom: 34px; margin: 0; background: color-mix(in srgb, var(--bad) 14%, var(--card)); border: 1px solid var(--bad); border-radius: 8px; padding: 8px 12px; font-size: 13px; z-index: 5; white-space: pre-wrap; }
</style>
