<script lang="ts">
// Line icons drawn as one SVG path each (24 × 24 grid, 1.7 px stroke), the same set as the demo.
export const PATHS = {
  diff: 'M12 4v8M8 8h8M8 18h8M5 3h14v18H5z', folder: 'M3 6h6l2 2h10v11H3z',
  compass: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm3.5 5.5-2 5-5 2 2-5z', server: 'M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01',
  layout: 'M3 4h18v16H3zM3 9h18M9 9v11', wrench: 'M14 7a4 4 0 0 0 5 5L11 20l-3-3 8-8a4 4 0 0 0-2-2Z', eye: 'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Zm10 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z',
  scale: 'M12 3v18M7 21h10M5 7h14M5 7l-3 7h6zM19 7l-3 7h6z', pen: 'M4 20l4-1L19 8l-3-3L5 16z', terminal: 'M4 4h16v16H4zM8 9l3 3-3 3M13 15h3',
  agents: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z', crown: 'M3 8l4 4 5-7 5 7 4-4-2 11H5z', side: 'M4 4h16v16H4zM9 4v16', live: 'M4 4h16v16H4zM15 4v16',
  check: 'M5 12l5 5 9-10', x: 'M6 6l12 12M18 6 6 18', file: 'M6 3h8l4 4v14H6zM14 3v4h4', chev: 'M6 9l6 6 6-6',
  users: 'M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM3 20a6 6 0 0 1 12 0M16 11a3 3 0 1 0 0-6M17 14a5 5 0 0 1 4 6',
  git: 'M6 3v12M6 15a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM18 9a9 9 0 0 1-9 9', plus: 'M12 5v14M5 12h14',
  book: 'M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z', search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14ZM20 20l-4-4', lock: 'M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3',
  gear: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6ZM12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1',
} as const
export type IconName = keyof typeof PATHS
</script>

<script setup lang="ts">
withDefaults(defineProps<{ name: IconName; size?: number }>(), { size: 18 })
</script>

<template>
  <svg class="icon" :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path :d="PATHS[name]" /></svg>
</template>

<style scoped>
.icon { flex: none; display: block; }
</style>
