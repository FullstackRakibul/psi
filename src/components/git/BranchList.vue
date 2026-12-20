<script setup lang="ts">
// Local branches (with ahead/behind against their upstream), remote branches and tags.
// Clicking one selects its tip in the graph.
import { useGit } from '../../stores/git'

const git = useGit()
const isCur = (i: number) => git.focus === 'branches' && git.cursor.branches === i
function pick(i: number) { git.focus = 'branches'; git.cursor.branches = i; void git.reveal(git.branchItems[i].id) }
</script>

<template>
  <div class="list" role="listbox" aria-label="Branches">
    <p v-if="git.refs?.detached" class="note warn">HEAD is detached at {{ git.refs.headId?.slice(0, 7) }}.</p>
    <template v-for="(it, i) in git.branchItems" :key="it.key">
      <p v-if="it.kind === 'remote' && (i === 0 || git.branchItems[i - 1].kind !== 'remote')" class="grp">Remote</p>
      <p v-if="it.kind === 'tag' && (i === 0 || git.branchItems[i - 1].kind !== 'tag')" class="grp">Tags</p>
      <button class="it" role="option" :aria-selected="isCur(i)" :class="{ cur: isCur(i), head: it.b?.current }" :title="it.name" @click="pick(i)">
        <span class="mk" :class="it.kind">{{ it.b?.current ? '●' : it.kind === 'tag' ? '#' : '' }}</span>
        <span class="p">{{ it.name }}</span>
        <span v-if="it.b?.upstream" class="ab" :title="`${it.b.ahead} ahead, ${it.b.behind} behind ${it.b.upstream}`">
          <template v-if="it.b.ahead">↑{{ it.b.ahead }}</template><template v-if="it.b.behind"> ↓{{ it.b.behind }}</template><template v-if="!it.b.ahead && !it.b.behind">✓</template>
        </span>
      </button>
    </template>
    <div class="more">
      <button class="chip" :aria-expanded="git.showRemote" @click="git.showRemote = !git.showRemote">{{ git.showRemote ? 'Hide' : 'Show' }} remote · {{ git.remoteBranches.length }}</button>
      <button class="chip" :aria-expanded="git.showTags" @click="git.showTags = !git.showTags">{{ git.showTags ? 'Hide' : 'Show' }} tags · {{ git.refs?.tags.length ?? 0 }}</button>
    </div>
  </div>
</template>

<style scoped>
.list { padding: 2px 0 6px; }
.note { font-size: 12px; margin: 2px 12px 4px; }
.warn { color: var(--warn); }
.grp { margin: 6px 0 2px; padding: 0 12px; font-size: 11px; font-weight: 600; color: var(--mut); text-transform: uppercase; letter-spacing: .04em; }
.it { display: flex; align-items: center; gap: 8px; width: 100%; border: 0; background: transparent; padding: 3px 12px; text-align: left; font-size: 13px; white-space: nowrap; }
.it:hover { background: var(--el); }
.it.cur { box-shadow: inset 2px 0 var(--acc); background: var(--el2); }
.it.head .p { font-weight: 600; }
.mk { width: 10px; font-size: 10px; color: var(--acc); text-align: center; }
.mk.tag { color: var(--warn); font: 700 11px var(--mono); }
.p { flex: 1; overflow: hidden; text-overflow: ellipsis; }
.ab { font: 11px var(--mono); color: var(--mut); }
.more { display: flex; gap: 2px; padding: 4px 6px 0; flex-wrap: wrap; }
.more .chip { font-size: 12px; }
</style>
