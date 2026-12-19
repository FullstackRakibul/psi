<script setup lang="ts">
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { lineDiff, stats } from '../lib/diff'
import type { DiffLine, Item, PermOption } from '../lib/types'

const props = defineProps<{ item: Extract<Item, { t: 'perm' }> }>()
const app = useApp()
const choice = ref<string>('')
const showDiff = ref(true)

const call = computed(() => props.item.params.toolCall ?? {})
const options = computed<PermOption[]>(() => props.item.params.options ?? [])
/** ACP tool calls may carry {type:'diff', path, oldText, newText} content: show it before approving. */
const diffs = computed<{ path: string; lines: DiffLine[]; added: number; deleted: number }[]>(() => (call.value.content ?? []).filter((c: any) => c.type === 'diff').map((c: any) => {
  const lines = lineDiff(c.oldText ?? '', c.newText ?? '')
  return { path: c.path as string, lines, ...stats(lines) }
}))
function submit() {
  const o = options.value.find(x => x.optionId === choice.value)
  void app.answer(props.item, o?.optionId ?? null, o?.name ?? 'Cancelled')
}
</script>

<template>
  <div class="q" :class="{ done: item.answer }">
    <div class="k">Permission</div>
    <h4>{{ call.title ?? 'The agent wants to make a change' }}</h4>
    <div v-for="d in diffs" :key="d.path" class="diff">
      <button class="dh" @click="showDiff = !showDiff">{{ d.path }} <span class="plus">+{{ d.added }}</span> <span class="minus">−{{ d.deleted }}</span> {{ showDiff ? '▾' : '▸' }}</button>
      <div v-if="showDiff" class="lines">
        <div v-for="(l, i) in d.lines.filter((x: DiffLine) => x.kind !== ' ')" :key="i" class="l" :class="l.kind === '+' ? 'a' : 'd'"><i>{{ l.kind === '+' ? '+' : '−' }}</i>{{ l.text }}</div>
      </div>
    </div>
    <div class="opts" role="radiogroup">
      <label v-for="o in options" :key="o.optionId" class="opt">
        <input v-model="choice" type="radio" :value="o.optionId" :disabled="!!item.answer" />
        <span><b>{{ o.name }}</b><small>{{ o.kind.startsWith('allow_always') ? 'Do not ask again in this session' : o.kind.startsWith('allow') ? 'Apply this change now' : 'Keep the files as they are' }}</small></span>
      </label>
    </div>
    <div v-if="!item.answer" class="act">
      <button class="btn pri" :disabled="!choice" @click="submit">Submit</button>
      <button class="btn" @click="app.answer(item, null, 'Dismissed')">Dismiss</button>
    </div>
    <p v-else class="res" :class="/allow/i.test(item.answer) ? 'ok' : 'no'">{{ item.answer }}</p>
  </div>
</template>

<style scoped>
.q { border: 1px solid var(--line); background: var(--card); border-radius: 12px; padding: 12px 14px; }
.q.done { opacity: .8; }
.k { font-size: 12px; color: var(--mut); }
h4 { margin: 2px 0 10px; font-size: 15px; }
.diff { border: 1px solid var(--line); border-radius: 8px; overflow: hidden; margin-bottom: 10px; }
.dh { width: 100%; text-align: left; border: 0; background: var(--el); padding: 6px 10px; font: 12.5px var(--mono); }
.lines { max-height: 220px; overflow: auto; font: 12px/1.6 var(--mono); }
.l { white-space: pre; padding: 0 10px; }
.l i { font-style: normal; display: inline-block; width: 16px; }
.l.a { background: var(--addbg); } .l.a i { color: var(--ok); }
.l.d { background: var(--delbg); } .l.d i { color: var(--bad); }
.opts { border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
.opt { display: flex; gap: 10px; padding: 9px 12px; border-bottom: 1px solid var(--line); cursor: pointer; }
.opt:last-child { border-bottom: 0; }
.opt input { accent-color: var(--acc); margin-top: 4px; }
.opt b { display: block; font-weight: 500; }
.opt small { color: var(--mut); }
.act { display: flex; gap: 8px; margin-top: 10px; }
.res { margin: 8px 0 0; font-weight: 600; font-size: 13px; }
.res.ok { color: var(--ok); } .res.no { color: var(--bad); }
</style>
