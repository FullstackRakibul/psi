<script setup lang="ts">
// Tabs inside a view (Changes: Files · Commits): a label, an optional counter, an orange underline.
import type { NavItem } from './types'
defineProps<{ items: NavItem[]; modelValue: string; label: string; size?: 'md' | 'sm' }>()
defineEmits<{ 'update:modelValue': [id: string] }>()
</script>

<template>
  <nav class="un" :class="size ?? 'md'" :aria-label="label">
    <button v-for="it in items" :key="it.id" type="button" class="tab" :class="{ on: it.id === modelValue }" :aria-current="it.id === modelValue ? 'page' : undefined" @click="$emit('update:modelValue', it.id)">
      <span v-if="it.icon" class="ic" aria-hidden="true">{{ it.icon }}</span>
      <span>{{ it.label }}</span>
      <span v-if="it.count != null" class="ct">{{ it.count }}</span>
    </button>
    <slot />
  </nav>
</template>

<style scoped>
.un { display: flex; align-items: stretch; gap: 8px; padding: 0 16px; border-bottom: 1px solid var(--border); background: var(--bg); overflow-x: auto; flex: none; }
.tab { position: relative; display: inline-flex; align-items: center; gap: 8px; border: 0; background: transparent; color: var(--muted); padding: 0 8px; height: 44px; font-size: 14px; white-space: nowrap; border-radius: var(--radius); }
.sm .tab { height: 40px; font-size: 13px; }
.tab:hover { color: var(--fg); }
.tab.on { color: var(--fg); font-weight: 600; }
.tab.on::after { content: ''; position: absolute; left: 6px; right: 6px; bottom: 0; height: 2px; border-radius: 2px; background: var(--brand); }
.ic { font-size: 16px; width: 18px; text-align: center; line-height: 1; }
.ct { min-width: 20px; padding: 0 6px; border-radius: 99px; background: var(--inset); font-size: 12px; font-weight: 500; line-height: 18px; text-align: center; color: var(--fg); }
</style>
