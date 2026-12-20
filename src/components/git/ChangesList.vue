<script setup lang="ts">
// Working-copy files: conflicts, staged, unstaged. `.env*` files never appear
// (psi-core leaves them out of status).
import { computed } from 'vue'
import { useGit } from '../../stores/git'

const git = useGit()
const groups = computed(() => [
  { id: 'conflict', title: 'Conflicts', list: git.files.filter(f => f.conflict) },
  { id: 'staged', title: 'Staged', list: git.files.filter(f => f.staged) },
  { id: 'unstaged', title: 'Changes', list: git.files.filter(f => !f.staged && !f.conflict) },
].filter(g => g.list.length))
const isCur = (f: (typeof git.files)[number]) => git.focus === 'files' && git.files[git.cursor.files] === f
const isShown = (f: (typeof git.files)[number]) => git.shown?.kind === 'work' && git.shown.path === f.path && git.shown.staged === f.staged
function open(f: (typeof git.files)[number]) {
  git.focus = 'files'; git.cursor.files = git.files.indexOf(f)
  void git.showWorkFile(f.path, f.staged)
}
const name = (p: string) => p.split('/').pop()
const dir = (p: string) => p.split('/').slice(0, -1).join('/')
</script>

<template>
  <div class="list" role="listbox" aria-label="Changed files">
    <p v-if="!git.files.length" class="empty dim">No changes. The working tree matches HEAD.</p>
    <template v-for="g in groups" :key="g.id">
      <p class="grp">{{ g.title }} <span class="dim">{{ g.list.length }}</span></p>
      <button v-for="f in g.list" :key="g.id + f.path" class="it" role="option" :aria-selected="isCur(f)" :class="{ cur: isCur(f), shown: isShown(f) }" :title="f.path" @click="open(f)">
        <span class="st" :class="'s' + (f.status === '?' ? 'U' : f.status === '!' ? 'C' : f.status)">{{ f.status === '?' ? 'U' : f.status === '!' ? '!' : f.status }}</span>
        <span class="p"><b>{{ name(f.path) }}</b> <span class="dim">{{ dir(f.path) }}</span></span>
        <span v-if="!f.conflict" class="n"><span class="plus">+{{ f.added }}</span> <span class="minus">−{{ f.deleted }}</span></span>
      </button>
    </template>
  </div>
</template>

<style scoped>
.list { padding: 2px 0 6px; }
.empty { font-size: 12px; padding: 4px 12px; margin: 0; }
.grp { margin: 6px 0 2px; padding: 0 12px; font-size: 11px; font-weight: 600; color: var(--mut); text-transform: uppercase; letter-spacing: .04em; }
.it { display: flex; align-items: baseline; gap: 8px; width: 100%; border: 0; background: transparent; padding: 3px 12px; text-align: left; font-size: 13px; white-space: nowrap; }
.it:hover { background: var(--el); }
.it.shown { background: var(--el); }
.it.cur { box-shadow: inset 2px 0 var(--acc); background: var(--el2); }
.p { flex: 1; overflow: hidden; text-overflow: ellipsis; }
.n { font: 11px var(--mono); }
.st { font: 700 11px var(--mono); width: 10px; }
.sM { color: var(--warn); } .sA, .sU { color: var(--ok); } .sD, .sC { color: var(--bad); }
</style>
