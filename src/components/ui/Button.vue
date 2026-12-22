<script setup lang="ts">
// Button: default, primary (the one orange action per card), danger, invisible.
withDefaults(defineProps<{ variant?: 'default' | 'primary' | 'danger' | 'invisible'; size?: 'sm' | 'md' | 'lg'; type?: 'button' | 'submit' }>(), { variant: 'default', size: 'md', type: 'button' })
</script>

<template>
  <button :type="type" class="b" :class="[variant, size]"><slot /></button>
</template>

<style scoped>
.b { display: inline-flex; align-items: center; justify-content: center; gap: 6px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--subtle); color: var(--fg); font-weight: 500; white-space: nowrap; transition: background var(--fade); }
.b:hover:not(:disabled) { background: var(--hover); }
.b:disabled { opacity: .5; cursor: default; }
.sm { height: 28px; padding: 0 10px; font-size: 12px; }
.md { height: 32px; padding: 0 14px; font-size: 14px; }
.lg { height: 40px; padding: 0 18px; font-size: 15px; }
.primary { background: var(--brand); border-color: var(--brand); color: var(--on-brand); font-weight: 600; }
.primary:hover:not(:disabled) { background: var(--brand); filter: brightness(1.06); }
.danger { color: var(--danger); }
.danger:hover:not(:disabled) { background: var(--danger); border-color: var(--danger); color: var(--on-accent); }
.invisible { border-color: transparent; background: transparent; color: var(--accent); }
</style>
