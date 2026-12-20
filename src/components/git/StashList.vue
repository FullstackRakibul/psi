<script setup lang="ts">
// Stash entries. A stash is a commit, so selecting one shows its files and diff below.
import { useGit } from '../../stores/git'

const git = useGit()
const isCur = (i: number) => git.focus === 'stash' && git.cursor.stash === i
async function pick(i: number) {
  git.focus = 'stash'; git.cursor.stash = i
  const s = git.refs?.stashes[i]
  if (s) await git.select(s.id)
}
</script>

<template>
  <div class="list" role="listbox" aria-label="Stash">
    <p v-if="!git.refs?.stashes.length" class="empty dim">No stashed changes.</p>
    <button v-for="(s, i) in git.refs?.stashes ?? []" :key="s.id" class="it" role="option" :aria-selected="isCur(i)" :class="{ cur: isCur(i), shown: git.selected === s.id }" :title="s.message" @click="pick(i)">
      <code class="dim">{{ s.index }}</code><span class="p">{{ s.message }}</span>
    </button>
  </div>
</template>

<style scoped>
.list { padding: 2px 0 6px; }
.empty { font-size: 12px; padding: 4px 12px; margin: 0; }
.it { display: flex; align-items: baseline; gap: 8px; width: 100%; border: 0; background: transparent; padding: 3px 12px; text-align: left; font-size: 13px; white-space: nowrap; }
.it:hover, .it.shown { background: var(--el); }
.it.cur { box-shadow: inset 2px 0 var(--acc); background: var(--el2); }
.p { flex: 1; overflow: hidden; text-overflow: ellipsis; }
code { font-size: 11px; }
</style>
