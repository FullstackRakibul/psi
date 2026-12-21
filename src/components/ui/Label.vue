<script setup lang="ts">
// Primer Label: a small outlined pill.
withDefaults(defineProps<{ tone?: 'default' | 'accent' | 'success' | 'attention' | 'danger' | 'done' }>(), { tone: 'default' })
</script>

<template>
  <span class="lbl" :class="tone"><slot /></span>
</template>

<style scoped>
.lbl { display: inline-flex; align-items: center; gap: 4px; height: 20px; padding: 0 7px; border: 1px solid var(--border); border-radius: 99px; font-size: 12px; font-weight: 500; line-height: 18px; color: var(--muted); white-space: nowrap; }
.accent { color: var(--accent); border-color: var(--accent); }
.success { color: var(--primary); border-color: var(--primary); }
.attention { color: var(--attention); border-color: var(--attention); }
.danger { color: var(--danger); border-color: var(--danger); }
.done { color: var(--done); border-color: var(--done); }
</style>
