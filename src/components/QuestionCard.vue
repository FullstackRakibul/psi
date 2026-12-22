<script setup lang="ts">
// Review card: the agent's proposed edit as a diff, and four answers.
// psi-core maps each answer to the option the agent offered.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { lineDiff, stats } from '../lib/diff'
import type { Decision, DiffLine, Item } from '../lib/types'
import Button from './ui/Button.vue'

const props = defineProps<{ item: Extract<Item, { t: 'perm' }> }>()
const app = useApp()
const showDiff = ref(true)
const asking = ref(false)
const note = ref('')

const call = computed(() => props.item.params.toolCall ?? {})
/** ACP tool calls may carry {type:'diff', path, oldText, newText} content: show it before approving. */
const diffs = computed<{ path: string; lines: DiffLine[]; added: number; deleted: number }[]>(() => (call.value.content ?? []).filter((c: any) => c.type === 'diff').map((c: any) => {
  const lines = lineDiff(c.oldText ?? '', c.newText ?? '')
  return { path: c.path as string, lines, ...stats(lines) }
}))
/** Totals across every file and folder in this review, as on a pull request. */
const total = computed(() => diffs.value.reduce((t, d) => ({ a: t.a + d.added, d: t.d + d.deleted }), { a: 0, d: 0 }))
const folders = computed(() => [...new Set(diffs.value.map(d => app.rootOf(d.path)?.label).filter(Boolean))])
const LABEL: Record<Decision, string> = { approve: 'Approved', approveChat: 'Approved for this chat', requestChanges: 'Changes requested', deny: 'Denied' }
const decide = (d: Decision) => void app.answer(props.item, d, LABEL[d], d === 'requestChanges' ? note.value : '')
</script>

<template>
  <div class="q" :class="{ done: item.answer }">
    <div class="k">Review</div>
    <h4>{{ call.title ?? 'The agent wants to make a change' }}</h4>
    <p v-if="diffs.length" class="sum">{{ diffs.length }} file{{ diffs.length > 1 ? 's' : '' }} <span class="plus">+{{ total.a }}</span> <span class="minus">−{{ total.d }}</span><template v-if="folders.length"> · {{ folders.join(', ') }}</template></p>
    <div v-for="d in diffs" :key="d.path" class="diff">
      <button class="dh" @click="showDiff = !showDiff"><code>{{ app.shortPath(d.path) }}</code> <span class="plus">+{{ d.added }}</span> <span class="minus">−{{ d.deleted }}</span> {{ showDiff ? '▾' : '▸' }}</button>
      <div v-if="showDiff" class="lines">
        <div v-for="(l, i) in d.lines.filter((x: DiffLine) => x.kind !== ' ')" :key="i" class="l" :class="l.kind === '+' ? 'a' : 'd'"><i>{{ l.kind === '+' ? '+' : '−' }}</i>{{ l.text }}</div>
      </div>
    </div>
    <template v-if="!item.answer">
      <div v-if="asking" class="ask">
        <textarea v-model="note" rows="3" placeholder="What should the agent do instead? This is sent as your next message." aria-label="Requested changes" />
        <div class="act">
          <Button size="sm" variant="primary" :disabled="!note.trim()" @click="decide('requestChanges')">Send request</Button>
          <Button size="sm" variant="invisible" @click="asking = false">Back</Button>
        </div>
      </div>
      <div v-else class="act">
        <Button size="sm" variant="primary" @click="decide('approve')">Approve</Button>
        <Button size="sm" title="Approve this and every later edit in this chat" @click="decide('approveChat')">Approve for this chat</Button>
        <Button size="sm" @click="asking = true">Request changes</Button>
        <Button size="sm" variant="danger" @click="decide('deny')">Deny</Button>
        <span class="grow" />
        <Button size="sm" variant="invisible" @click="app.answer(item, null, 'Dismissed')">Dismiss</Button>
      </div>
    </template>
    <p v-else class="res" :class="item.answer.startsWith('Approved') ? 'ok' : 'no'">{{ item.answer }}</p>
  </div>
</template>

<style scoped>
.q { border: 1px solid var(--border); background: var(--bg); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
.q.done { opacity: .8; box-shadow: none; }
.k { font-size: 12px; font-weight: 600; color: var(--attention); text-transform: uppercase; letter-spacing: .04em; }
h4 { margin: 2px 0 6px; font-size: 15px; }
.sum { margin: 0 0 10px; font-size: 13px; color: var(--muted); }
.diff { border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; margin-bottom: 10px; }
.dh { display: flex; gap: 8px; align-items: center; width: 100%; text-align: left; border: 0; border-bottom: 1px solid var(--border); background: var(--subtle); padding: 6px 10px; font-size: 12.5px; }
.lines { max-height: 260px; overflow: auto; font: 12px/1.6 var(--mono); }
.l { white-space: pre; padding: 0 10px; }
.l i { font-style: normal; display: inline-block; width: 16px; }
.l.a { background: var(--add-bg); } .l.a i { color: var(--primary); }
.l.d { background: var(--del-bg); } .l.d i { color: var(--danger); }
.act { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
.grow { flex: 1; }
.ask { display: grid; gap: 8px; }
textarea { width: 100%; box-sizing: border-box; resize: vertical; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); padding: 8px; font: inherit; }
.res { margin: 8px 0 0; font-weight: 600; font-size: 13px; }
.res.ok { color: var(--primary); } .res.no { color: var(--danger); }
</style>
