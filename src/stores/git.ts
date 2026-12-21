// State of the Git view. Reads go through the Backend (git2 in psi-core, or the
// browser mock); the graph layout comes from lib/lanes.ts.

import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { backend, type Backend } from '../lib/api'
import { lanes, type LaneRow } from '../lib/lanes'
import { useApp } from './app'
import type { BranchInfo, CommitDetail, CommitInfo, DiffLine, LogEntry, RefsInfo, StatusInfo } from '../lib/types'

export type Panel = 'files' | 'branches' | 'commits' | 'stash'
/** What the bottom pane shows: a commit (with one of its files) or a working-copy file. */
export type Shown =
  | { kind: 'commit'; id: string; path: string | null }
  | { kind: 'work'; path: string; staged: boolean }
  | null

export const ROW = 34

export const useGit = defineStore('git', () => {
  let api!: Backend
  const loading = ref(false)
  const error = ref<string | null>(null)
  const notRepo = ref(false)
  /** The folder whose history is shown: one of the included, git-tracked roots. */
  const root = ref<string | null>(null)
  const repos = computed(() => useApp().included.filter(r => r.tracked))
  const refs = ref<RefsInfo | null>(null)
  const status = ref<StatusInfo>({ staged: [], unstaged: [], conflicted: [] })
  // shallowRef: 10,000 commits do not need deep reactivity.
  const commits = shallowRef<CommitInfo[]>([])
  const rows = shallowRef<LaneRow[]>([])
  const more = ref(false)
  const all = ref(true)
  const query = ref('')
  const focus = ref<Panel>('commits')
  const selected = ref<string | null>(null)
  const detail = ref<CommitDetail | null>(null)
  const shown = ref<Shown>(null)
  const diff = ref<DiffLine[]>([])
  const diffError = ref<string | null>(null)
  /** Cursor per left-column list, for j/k. */
  const cursor = ref<Record<Exclude<Panel, 'commits'>, number>>({ files: 0, branches: 0, stash: 0 })
  /** Narrow layout: which single pane is visible. */
  const pane = ref<'changes' | 'graph' | 'diff'>('graph')
  const showRemote = ref(false)
  const showTags = ref(false)
  /** Git programs psi ran, for the command log. */
  const log = ref<LogEntry[]>([])

  const index = computed(() => new Map(commits.value.map((c, i) => [c.id, i])))
  /** Branch and tag names by commit id, for the refs column. */
  const labels = computed(() => {
    const m = new Map<string, { name: string; kind: 'head' | 'local' | 'remote' | 'tag' }[]>()
    const add = (id: string, l: { name: string; kind: 'head' | 'local' | 'remote' | 'tag' }) => { const a = m.get(id); if (a) a.push(l); else m.set(id, [l]) }
    for (const b of refs.value?.branches ?? []) add(b.id, { name: b.name, kind: b.current ? 'head' : b.remote ? 'remote' : 'local' })
    for (const t of refs.value?.tags ?? []) add(t.id, { name: t.name, kind: 'tag' })
    if (refs.value?.detached && refs.value.headId) add(refs.value.headId, { name: 'HEAD', kind: 'head' })
    return m
  })
  const q = computed(() => query.value.trim().toLowerCase())
  /** Ids that match the search; null when there is no search (everything matches). */
  const matches = computed<Set<string> | null>(() => {
    if (!q.value) return null
    const s = q.value
    return new Set(commits.value.filter(c => c.summary.toLowerCase().includes(s) || c.author.toLowerCase().includes(s) || c.email.toLowerCase().includes(s) || c.id.startsWith(s)).map(c => c.id))
  })
  const localBranches = computed(() => refs.value?.branches.filter(b => !b.remote) ?? [])
  const remoteBranches = computed(() => refs.value?.branches.filter(b => b.remote) ?? [])
  /** Rows of the branch list, in display order (j/k walks this). */
  const branchItems = computed(() => [
    ...localBranches.value.map(b => ({ key: 'l:' + b.name, name: b.name, id: b.id, kind: 'local' as const, b: b as BranchInfo | null })),
    ...(showRemote.value ? remoteBranches.value.map(b => ({ key: 'r:' + b.name, name: b.name, id: b.id, kind: 'remote' as const, b: b as BranchInfo | null })) : []),
    ...(showTags.value ? (refs.value?.tags ?? []).map(t => ({ key: 't:' + t.name, name: t.name, id: t.id, kind: 'tag' as const, b: null as BranchInfo | null })) : []),
  ])
  /** Changed files in display order: conflicts, staged, unstaged. */
  const files = computed(() => [
    ...status.value.conflicted.map(path => ({ path, staged: false, conflict: true, status: '!' as const, added: 0, deleted: 0 })),
    ...status.value.staged.map(f => ({ ...f, staged: true, conflict: false })),
    ...status.value.unstaged.map(f => ({ ...f, staged: false, conflict: false })),
  ])

  async function guard<T>(p: Promise<T>): Promise<T | undefined> {
    try { return await p } catch (e) { error.value = String(e); return undefined }
  }

  async function open() {
    api ??= await backend
    await refresh()
  }

  /** Reload refs, status and the first page of history, keeping the selection. */
  async function refresh() {
    api ??= await backend
    if (!root.value || !repos.value.some(r => r.id === root.value)) {
      const next = repos.value[0]?.id ?? null
      if (next !== root.value) { root.value = next; commits.value = []; selected.value = null }
    }
    const id = root.value
    if (!id) { notRepo.value = true; refs.value = null; commits.value = []; rows.value = []; return }
    loading.value = true; error.value = null
    try {
      const r = await api.gitRefs(id).catch(e => { if (/not a git repository/i.test(String(e))) { notRepo.value = true; return null } throw e })
      if (!r) { refs.value = null; commits.value = []; rows.value = []; return }
      notRepo.value = false
      refs.value = r
      status.value = await api.gitStatus(id)
      // Reload as many commits as were loaded before, so the scroll position holds.
      const want = Math.max(commits.value.length, 1)
      let list: CommitInfo[] = [], skip = 0, page
      do { page = await api.gitLog(id, all.value, skip); list = list.concat(page.commits); skip += page.commits.length } while (page.more && list.length < want)
      setCommits(list, page.more)
      if (!selected.value || !index.value.has(selected.value)) await select(r.headId && index.value.has(r.headId) ? r.headId : list[0]?.id ?? null)
    } catch (e) { error.value = String(e) } finally { loading.value = false }
  }

  function setCommits(list: CommitInfo[], hasMore: boolean) {
    commits.value = list
    rows.value = lanes(list)
    more.value = hasMore
  }

  async function loadMore() {
    if (!more.value || loading.value) return
    loading.value = true
    if (!root.value) return
    const page = await guard(api.gitLog(root.value, all.value, commits.value.length))
    loading.value = false
    if (page) setCommits(commits.value.concat(page.commits), page.more)
  }

  async function setAll(v: boolean) { all.value = v; commits.value = []; await refresh() }
  async function setRoot(id: string) { root.value = id; commits.value = []; selected.value = null; await refresh() }

  async function select(id: string | null) {
    selected.value = id
    detail.value = null
    if (!id || !root.value) { shown.value = null; diff.value = []; return }
    const d = await guard(api.gitCommitDetail(root.value, id))
    if (selected.value !== id || !d) return
    detail.value = d
    await showCommitFile(id, d.files[0]?.path ?? null)
  }

  async function showCommitFile(id: string, path: string | null) {
    shown.value = { kind: 'commit', id, path }
    diff.value = []; diffError.value = null
    if (!path) return
    if (!root.value) return
    try { const lines = await api.gitCommitDiff(root.value, id, path); if (shown.value?.kind === 'commit' && shown.value.path === path) diff.value = lines } catch (e) { diffError.value = String(e) }
  }

  async function showWorkFile(path: string, staged: boolean) {
    shown.value = { kind: 'work', path, staged }
    diff.value = []; diffError.value = null
    const base = repos.value.find(r => r.id === root.value)?.path
    if (!base) return
    try { const lines = await api.fileDiff(base + '/' + path); if (shown.value?.kind === 'work' && shown.value.path === path) diff.value = lines } catch (e) { diffError.value = String(e) }
  }

  /** Select a commit by id, loading more pages until it is in the list (or history ends). */
  async function reveal(id: string) {
    while (!index.value.has(id) && more.value) { const n = commits.value.length; await loadMore(); if (commits.value.length === n) break }
    if (index.value.has(id)) { focus.value = 'commits'; await select(id) }
  }

  /** j/k in the commit list; skips rows the search dims. */
  async function step(delta: number) {
    const list = commits.value
    if (!list.length) return
    let i = selected.value ? index.value.get(selected.value) ?? -1 : -1
    const m = matches.value
    do { i += delta } while (m && i >= 0 && i < list.length && !m.has(list[i].id))
    if (i >= list.length - 20) void loadMore()
    if (i >= 0 && i < list.length) await select(list[i].id)
  }

  return {
    loading, error, notRepo, root, repos, refs, status, commits, rows, more, all, query, focus, selected, detail, shown, diff, diffError, cursor, pane, showRemote, showTags, log,
    index, labels, matches, localBranches, remoteBranches, branchItems, files,
    open, refresh, loadMore, setAll, setRoot, select, showCommitFile, showWorkFile, reveal, step,
  }
})
