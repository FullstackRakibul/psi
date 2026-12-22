<script setup lang="ts">
// One folding sidebar section: a header row (chevron, title, summary) and a body that
// opens and closes in 200 ms (grid-row transition). The fold state lives in the layout store.
import Icon from '../components/ui/Icon.vue'
import { useLayout, type Group } from '../stores/layout'

defineProps<{ id: Group; title: string; summary?: string | number; grow?: boolean }>()
const layout = useLayout()
</script>

<template>
  <section class="grp" :class="{ grow }" :data-open="layout.open[id]">
    <button class="ghead" type="button" :aria-expanded="layout.open[id]" @click="layout.toggle(id)">
      <Icon name="chev" :size="14" class="chev" />
      <span>{{ title }}</span>
      <span v-if="summary !== undefined" class="sum">{{ summary }}</span>
    </button>
    <div class="gbody"><div class="inner"><slot /></div></div>
    <slot name="folded" />
  </section>
</template>

<style scoped>
.grp { display: flex; flex-direction: column; min-height: 0; flex: none; border-top: 1px solid var(--border); }
.grp:first-child { border-top: 0; }
.grp.grow[data-open='true'] { flex: 1; }
.ghead { display: flex; align-items: center; gap: 8px; width: 100%; border: 0; background: none; padding: 9px 14px 7px; font-size: 12px; font-weight: 600; color: var(--muted); text-align: left; }
.ghead:hover { color: var(--fg); }
.chev { transition: transform .18s; }
.grp[data-open='false'] .chev { transform: rotate(-90deg); }
.sum { margin-left: auto; font-weight: 500; }
.gbody { display: grid; grid-template-rows: 1fr; transition: grid-template-rows .2s ease; min-height: 0; }
.grow .gbody { flex: 1; }
.grp[data-open='false'] .gbody { grid-template-rows: 0fr; }
.inner { overflow: hidden; min-height: 0; }
.grow[data-open='true'] .inner { overflow: auto; overscroll-behavior: contain; }
</style>
