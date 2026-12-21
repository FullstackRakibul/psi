<script setup lang="ts">
// Primer UnderlineNav: tabs with an icon, a label and an optional counter.
import type { NavItem } from './types'
defineProps<{ items: NavItem[]; modelValue: string; label: string; size?: 'md' | 'sm' }>()
defineEmits<{ 'update:modelValue': [id: string] }>()
</script>

<template>
  <nav class="un" :class="size ?? 'md'" :aria-label="label">
    <button v-for="it in items" :key="it.id" class="tab" :class="{ on: it.id === modelValue }" :aria-current="it.id === modelValue ? 'page' : undefined" @click="$emit('update:modelValue', it.id)">
      <span v-if="it.icon" class="ic" aria-hidden="true">{{ it.icon }}</span>
      <span>{{ it.label }}</span>
      <span v-if="it.count != null" class="ct">{{ it.count }}</span>
    </button>
    <slot />
  </nav>
</template>

<style scoped>
.un { display: flex; align-items: stretch; gap: 8px; padding: 0 16px; border-bottom: 1px solid var(--border); background: var(--bg); overflow-x: auto; flex: none; }
.tab { position: relative; display: inline-flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--fg); padding: 0 8px; height: 48px; font-size: 14px; white-space: nowrap; border-radius: var(--radius); }
.sm .tab { height: 40px; font-size: 13px; }
.tab:hover { background: var(--hover); }
.tab.on { font-weight: 600; }
.tab.on::after { content: ''; position: absolute; left: 0; right: 0; bottom: 0; height: 2px; border-radius: 2px; background: var(--done); }
.ic { font-size: 18px; width: 20px; text-align: center; color: var(--muted); line-height: 1; }
.tab.on .ic { color: var(--fg); }
.ct { min-width: 20px; padding: 0 6px; border-radius: 99px; background: var(--selected); font-size: 12px; font-weight: 500; line-height: 18px; text-align: center; }
</style>
