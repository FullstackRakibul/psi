<script setup lang="ts">
// Changes, like a pull request: "Files changed" (grouped by folder, unified
// diff, Viewed, Revert) and "Commits" (the git graph).
import { computed, ref, watch } from 'vue'
import { useApp } from '../stores/app'
import { useNav } from '../stores/nav'
import type { DiffLine } from '../lib/types'
import UnderlineNav from '../components/ui/UnderlineNav.vue'
import Blankslate from '../components/ui/Blankslate.vue'
import Button from '../components/ui/Button.vue'
import GitView from '../components/git/GitView.vue'

const app = useApp()
const nav = useNav()
const viewed = ref(new Set<string>())
const picked = ref<string | null>(null)
const lines = ref<DiffLine[]>([])
const err = ref('')

const tabs = computed(() => [{ id: 'files', label: 'Files changed', count: app.changes.length }, { id: 'commits', label: 'Commits' }])
/** One group per included folder that has changes; the header is the folder's label. */
const groups = computed(() => app.included.map(r => ({ root: r, files: app.changes.filter(c => c.root === r.id) })).filter(g => g.files.length))
const untracked = computed(() => app.included.filter(r => !r.tracked))
const totals = computed(() => app.changes.reduce((t, c) => ({ a: t.a + c.added, d: t.d + c.deleted }), { a: 0, d: 0 }))
const current = computed(() => app.changes.find(c => c.abs === picked.value) ?? null)
/** Viewed is kept per version of a file: a new edit clears it, as on a pull request. */
const sig = (abs: string) => { const c = app.changes.find(x => x.abs === abs); return c ? `${abs}|${c.status}|${c.added}|${c.deleted}` : abs }
const isViewed = (abs: string) => viewed.value.has(sig(abs))
const viewedCount = computed(() => app.changes.filter(c => isViewed(c.abs)).length)

// Registered first, so the immediate pick below also loads its diff.
watch(picked, () => void load())
watch(() => app.changes.map(c => c.path + c.added + c.deleted).join(), () => {
  if (!current.value) picked.value = app.changes[0]?.abs ?? null
  else void load()
}, { immediate: true })
async function load() {
  lines.value = []; err.value = ''
  if (!picked.value) return
  try { lines.value = await app.fileDiff(picked.value) } catch (e) { err.value = String(e) }
}
function toggleViewed(p: string) { const s = new Set(viewed.value), k = sig(p); s.has(k) ? s.delete(k) : s.add(k); viewed.value = s }
async function revert(p: string) { const k = sig(p); await app.revert(p); viewed.value.delete(k) }
</script>

<template>
  <div class="changes">
    <UnderlineNav :items="tabs" :model-value="nav.changesTab" label="Changes" size="sm" @update:model-value="nav.changesTab = $event as 'files' | 'commits'">
      <span class="grow" />
      <span v-if="nav.changesTab === 'files' && app.changes.length" class="tot"><span class="plus">+{{ totals.a }}</span> <span class="minus">−{{ totals.d }}</span> · {{ viewedCount }} / {{ app.changes.length }} viewed</span>
      <button class="ib" title="Refresh" aria-label="Refresh" @click="app.refreshChanges()">↻</button>
    </UnderlineNav>

    <GitView v-if="nav.changesTab === 'commits'" />
    <Blankslate v-else-if="!app.included.length" icon="▭" title="No folder yet" text="Attach a project folder to see every change an agent makes.">
      <Button variant="primary" @click="app.addFolder()">Add folder</Button>
    </Blankslate>
    <Blankslate v-else-if="!app.changes.length" icon="✓" title="No changes" :text="untracked.length ? 'Tracked folders match their last commit. Track the others to see their edits too.' : 'Everything matches the last commit. Edits from agents and from you show up here.'">
      <Button v-for="r in untracked" :key="r.id" variant="primary" @click="app.track(r.id)">Track {{ r.label }}</Button>
    </Blankslate>

    <div v-else class="files">
      <aside class="tree" aria-label="Changed files">
        <template v-for="g in groups" :key="g.root.id">
          <p class="grp" :title="g.root.path">▭ {{ g.root.label }} <span v-if="g.root.role" class="dim">· {{ g.root.role }}</span> <span class="dim">{{ g.files.length }}</span></p>
          <button v-for="c in g.files" :key="c.abs" class="f" :class="{ on: c.abs === picked, seen: isViewed(c.abs) }" :title="c.abs" @click="picked = c.abs">
            <span class="st" :class="c.status">{{ c.status }}</span>
            <span class="p">{{ c.path.split('/').pop() }} <span class="dim">{{ c.path.split('/').slice(0, -1).join('/') }}</span></span>
            <span class="plus">+{{ c.added }}</span><span class="minus">−{{ c.deleted }}</span>
          </button>
        </template>
        <p v-for="r in untracked" :key="r.id" class="grp dim">▭ {{ r.label }} · not tracked <button class="chip" @click="app.track(r.id)">Track</button></p>
      </aside>
      <section v-if="current" class="diff">
        <header class="fh">
          <span class="st" :class="current.status">{{ current.status }}</span>
          <code class="path" :title="current.abs">{{ app.shortPath(current.abs) }}</code>
          <span class="plus">+{{ current.added }}</span><span class="minus">−{{ current.deleted }}</span>
          <span class="grow" />
          <label class="vw"><input type="checkbox" :checked="isViewed(current.abs)" @change="toggleViewed(current.abs)" /> Viewed</label>
          <Button size="sm" @click="app.openFile(current.abs); nav.go('pencil')">Open</Button>
          <Button size="sm" variant="danger" @click="revert(current.abs)">Revert</Button>
        </header>
        <div class="body scroll">
          <p v-if="err" class="minus pad">{{ err }}</p>
          <div v-for="(l, i) in lines" :key="i" class="l" :class="{ a: l.kind === '+', d: l.kind === '-' }">
            <span>{{ l.old ?? '' }}</span><span>{{ l.new ?? '' }}</span><i>{{ l.kind === ' ' ? '' : l.kind === '+' ? '+' : '−' }}</i><code>{{ l.text }}</code>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.changes { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.grow { flex: 1; }
.tot { align-self: center; font-size: 13px; color: var(--muted); white-space: nowrap; }
.changes > :deep(.un) .ib { align-self: center; }
.files { flex: 1; min-height: 0; display: grid; grid-template-columns: 300px minmax(0, 1fr); gap: 16px; padding: 16px; }
.tree { overflow: auto; border: 1px solid var(--border); border-radius: var(--radius); padding: 4px 0; }
.grp { margin: 4px 0; padding: 4px 12px; font-size: 12px; font-weight: 600; color: var(--muted); }
.f { display: flex; align-items: baseline; gap: 6px; width: 100%; border: 0; background: transparent; text-align: left; padding: 5px 12px; font-size: 13px; white-space: nowrap; }
.f:hover { background: var(--hover); }
.f.on { background: var(--selected); }
.f.seen .p { color: var(--faint); }
.p { flex: 1; overflow: hidden; text-overflow: ellipsis; }
.st { font: 700 11px var(--mono); width: 10px; } .st.M { color: var(--attention); } .st.A { color: var(--primary); } .st.D { color: var(--danger); }
.diff { display: flex; flex-direction: column; min-height: 0; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
.fh { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--subtle); border-bottom: 1px solid var(--border); font-size: 13px; }
.path { font-size: 12.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.vw { display: inline-flex; gap: 6px; align-items: center; border: 1px solid var(--border); border-radius: var(--radius); padding: 0 10px; height: 28px; font-size: 12px; background: var(--bg); cursor: pointer; }
.body { flex: 1; font: 12.5px/1.6 var(--mono); padding-bottom: 8px; }
.pad { padding: 8px 12px; margin: 0; font-family: var(--font); }
.l { display: grid; grid-template-columns: 44px 44px 18px minmax(0, 1fr); white-space: pre; padding-right: 12px; }
.l > span { color: var(--faint); text-align: right; padding-right: 8px; user-select: none; }
.l i { font-style: normal; text-align: center; }
.l.a { background: var(--add-bg); } .l.a i { color: var(--primary); }
.l.d { background: var(--del-bg); } .l.d i { color: var(--danger); }
</style>
