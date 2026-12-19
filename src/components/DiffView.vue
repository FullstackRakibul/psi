<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useApp } from '../stores/app'
import type { DiffLine } from '../lib/types'

const props = defineProps<{ path: string }>()
const app = useApp()
const lines = ref<DiffLine[]>([])
const err = ref('')
onMounted(async () => { try { lines.value = await app.fileDiff(props.path) } catch (e) { err.value = String(e) } })
const added = computed(() => lines.value.filter(l => l.kind === '+').length)
const deleted = computed(() => lines.value.filter(l => l.kind === '-').length)
</script>

<template>
  <div class="diff scroll">
    <p class="h dim">Working copy vs last commit · <span class="plus">+{{ added }}</span> <span class="minus">−{{ deleted }}</span></p>
    <p v-if="err" class="h minus">{{ err }}</p>
    <div v-for="(l, i) in lines" :key="i" class="l" :class="{ a: l.kind === '+', d: l.kind === '-' }">
      <span>{{ l.old ?? '' }}</span><span>{{ l.new ?? '' }}</span><i>{{ l.kind === ' ' ? '' : l.kind === '+' ? '+' : '−' }}</i><code>{{ l.text }}</code>
    </div>
  </div>
</template>

<style scoped>
.diff { flex: 1; font: 12.5px/1.6 var(--mono); padding-bottom: 12px; }
.h { font: 12px system-ui, sans-serif; padding: 8px 12px; margin: 0; }
.l { display: grid; grid-template-columns: 40px 40px 18px minmax(0, 1fr); white-space: pre; padding-right: 12px; }
.l > span { color: var(--dim); text-align: right; padding-right: 8px; user-select: none; }
.l i { font-style: normal; text-align: center; }
.l.a { background: var(--addbg); } .l.a i { color: var(--ok); }
.l.d { background: var(--delbg); } .l.d i { color: var(--bad); }
</style>
