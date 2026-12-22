// Folder actions of the app store: add, remove, include/exclude or make
// read-only, and track with git. Rust checks every path; this only calls it.
import type { Ref } from 'vue'
import type { Backend } from '../lib/api'
import type { RootPatch, RootView, Tab } from '../lib/types'

interface Ctx {
  api: () => Backend
  roots: Ref<RootView[]>
  tabs: Ref<Tab[]>
  activeTab: Ref<string | null>
  guard: <T>(p: Promise<T>) => Promise<T | undefined>
  refreshChanges: () => Promise<void>
}

export function folderActions({ api, roots, tabs, activeTab, guard, refreshChanges }: Ctx) {
  /** Close tabs of files under `dir` (a folder that left the context). */
  function closeUnder(dir: string) {
    tabs.value = tabs.value.filter(t => !t.path.startsWith(dir + '/'))
    if (!tabs.value.some(t => t.id === activeTab.value)) activeTab.value = tabs.value.at(-1)?.id ?? null
  }
  /** Pick a folder and add it to the context. */
  async function addFolder(path?: string, role?: string) {
    const p = path ?? (await api().pickFolder())
    if (!p) return
    const list = await guard(api().addRoot(p, role)); if (!list) return
    roots.value = list
    await refreshChanges()
  }
  async function removeFolder(id: string) {
    const r = roots.value.find(x => x.id === id)
    const list = await guard(api().removeRoot(id)); if (!list) return
    roots.value = list
    if (r) closeUnder(r.path)
    await refreshChanges()
  }
  async function updateFolder(id: string, patch: RootPatch) {
    const list = await guard(api().updateRoot(id, patch)); if (!list) return
    roots.value = list
    await refreshChanges()
  }
  async function track(root: string) { await guard(api().trackChanges(root)); roots.value = await api().listRoots(); await refreshChanges() }
  return { addFolder, removeFolder, updateFolder, track }
}
