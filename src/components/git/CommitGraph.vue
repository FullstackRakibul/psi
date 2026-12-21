<script setup lang="ts">
// The commit list with its lane graph. Only the rows in view (plus a margin)
// are in the DOM, each with one small SVG, so 10,000 commits scroll like 50.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { ago } from '../../lib/diff'
import { segPath, type Y } from '../../lib/lanes'
import { ROW, useGit } from '../../stores/git'

const git = useGit()
const sc = ref<HTMLElement | null>(null)
const top = ref(0)
const height = ref(600)
const LANE = 14
const PALETTE = ['var(--acc)', 'var(--ok)', 'var(--warn)', 'var(--bad)', 'var(--mut)']
const paint = (i: number) => PALETTE[i % PALETTE.length]
const x = (col: number) => 9 + col * LANE
const y = (p: Y) => p * (ROW / 2)

/** Graph column width: wide enough for the widest row, capped so text keeps its room. */
const lanesWide = computed(() => { let w = 1; for (const r of git.rows) if (r.width > w) w = r.width; return Math.min(w, 14) })
const gw = computed(() => x(lanesWide.value - 1) + 12)

const first = computed(() => Math.max(0, Math.floor(top.value / ROW) - 8))
const last = computed(() => Math.min(git.commits.length, Math.ceil((top.value + height.value) / ROW) + 8))
const visible = computed(() => {
  const out = []
  for (let i = first.value; i < last.value; i++) out.push(i)
  return out
})

function onScroll() {
  const el = sc.value!
  top.value = el.scrollTop
  if (git.more && el.scrollTop + el.clientHeight > el.scrollHeight - ROW * 40) void git.loadMore()
}
let ro: ResizeObserver | null = null
onMounted(() => { ro = new ResizeObserver(() => { height.value = sc.value?.clientHeight ?? 600 }); if (sc.value) ro.observe(sc.value) })
onUnmounted(() => ro?.disconnect())

// Keep the selected row in view when j/k or a branch click moves it.
watch(() => git.selected, id => {
  const i = id ? git.index.get(id) : undefined
  const el = sc.value
  if (i === undefined || !el) return
  const rowTop = i * ROW
  if (rowTop < el.scrollTop) el.scrollTop = rowTop
  else if (rowTop + ROW > el.scrollTop + el.clientHeight) el.scrollTop = rowTop + ROW - el.clientHeight
})

const fmt = (s: number) => new Date(s * 1000).toLocaleString()
defineExpose({ el: sc })
</script>

<template>
  <div class="graph" role="grid" aria-label="Commits" :aria-rowcount="git.commits.length">
    <div class="head row" :style="{ '--gw': gw + 'px' }" role="row">
      <span role="columnheader">Graph</span><span role="columnheader">Refs</span><span role="columnheader">Message</span>
      <span role="columnheader">Author</span><span role="columnheader">Date</span><span role="columnheader">Hash</span>
    </div>
    <div ref="sc" class="body" tabindex="-1" @scroll.passive="onScroll">
      <div class="spacer" :style="{ height: git.commits.length * ROW + 'px', '--gw': gw + 'px' }">
        <div v-for="i in visible" :key="git.commits[i].id" class="row c" role="row" :aria-rowindex="i + 1"
          :aria-selected="git.selected === git.commits[i].id"
          :class="{ sel: git.selected === git.commits[i].id, dimmed: git.matches && !git.matches.has(git.commits[i].id) }"
          :style="{ transform: `translateY(${i * ROW}px)` }" @click="git.focus = 'commits'; git.select(git.commits[i].id)">
          <svg :width="gw" :height="ROW" aria-hidden="true">
            <path v-for="(s, k) in git.rows[i].segs" :key="k" :d="segPath(s, x, y)" :style="{ stroke: paint(s[4]) }" />
            <circle :cx="x(git.rows[i].col)" :cy="ROW / 2" :r="git.commits[i].parents.length > 1 ? 3.5 : 4.5"
              :class="{ head: git.commits[i].id === git.refs?.headId }" :style="{ stroke: paint(git.rows[i].color), fill: git.commits[i].id === git.refs?.headId ? paint(git.rows[i].color) : undefined }" />
          </svg>
          <span class="refs">
            <b v-for="l in git.labels.get(git.commits[i].id) ?? []" :key="l.kind + l.name" class="ref" :class="l.kind" :title="l.kind === 'tag' ? 'Tag ' + l.name : l.name">{{ l.name }}</b>
          </span>
          <span class="msg" :title="git.commits[i].summary">{{ git.commits[i].summary }}</span>
          <span class="who" :class="{ agent: git.commits[i].agent }" :title="git.commits[i].author + ' <' + git.commits[i].email + '>' + (git.commits[i].agent ? ' · agent' : '')">{{ git.commits[i].author }}</span>
          <span class="when dim" :title="fmt(git.commits[i].time)">{{ ago(git.commits[i].time * 1000) }}</span>
          <code class="hash dim">{{ git.commits[i].short }}</code>
        </div>
      </div>
      <p v-if="git.loading && !git.commits.length" class="note dim">Reading history…</p>
      <p v-else-if="!git.commits.length" class="note dim">No commits yet.</p>
    </div>
  </div>
</template>

<style scoped>
.graph { display: flex; flex-direction: column; min-height: 0; flex: 1; container-type: inline-size; }
/* Every row is its own grid, so every column but the message has a fixed width. */
.row { display: grid; grid-template-columns: var(--gw, 40px) 128px minmax(120px, 1fr) 120px 84px 62px; align-items: center; gap: 0 10px; padding-right: 10px; }
.row > * { overflow: hidden; }
.body { overflow-x: hidden; }
@container (max-width: 760px) { .row { grid-template-columns: var(--gw, 40px) 96px minmax(100px, 1fr) 96px 70px 0; } .row > :nth-child(6) { visibility: hidden; } }
@container (max-width: 560px) { .row { grid-template-columns: var(--gw, 40px) 80px minmax(80px, 1fr) 0 64px 0; } .row > :nth-child(4) { visibility: hidden; } }
.head { --gw: 40px; height: 26px; font-size: 11px; color: var(--dim); border-bottom: 1px solid var(--line); flex: none; padding-left: 0; }
.head span:first-child { padding-left: 6px; }
.body { flex: 1; min-height: 0; overflow: auto; position: relative; outline: none; }
.spacer { position: relative; }
.c { position: absolute; left: 0; right: 0; height: 34px; font-size: 13px; cursor: default; white-space: nowrap; }
.c:hover { background: color-mix(in srgb, var(--el) 60%, transparent); }
.c.sel { background: var(--el2); }
.c.dimmed { opacity: .32; }
svg { display: block; overflow: visible; }
path { fill: none; stroke-width: 2; stroke-linecap: round; }
circle { fill: var(--bg); stroke-width: 2; }
.c.sel circle:not(.head) { fill: var(--el2); }
.refs { display: flex; align-items: center; gap: 4px; overflow: hidden; }
.ref { height: 20px; font: 600 11px/18px var(--mono); padding: 0 6px; border-radius: 4px; border: 1px solid var(--line); color: var(--mut); overflow: hidden; text-overflow: ellipsis; max-width: 140px; flex: none; }
.ref.head { background: var(--acc); border-color: var(--acc); color: var(--on-accent); }
.ref.local { border-color: var(--acc); color: var(--acc); }
.ref.remote { color: var(--dim); }
.ref.tag { border-color: var(--warn); color: var(--warn); }
.msg, .who { overflow: hidden; text-overflow: ellipsis; }
.who { color: var(--mut); }
.who.agent { color: var(--star); }
.when { font-size: 12px; }
.hash { font-size: 12px; }
.note { padding: 16px; margin: 0; font-size: 13px; }
</style>
