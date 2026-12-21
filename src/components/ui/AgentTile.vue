<script setup lang="ts">
// Monogram tile in two palette colours, picked from the name so it never changes.
// No company logos: a registry icon (already downloaded as SVG) may replace the letters.
import { computed } from 'vue'

const props = withDefaults(defineProps<{ name: string; size?: number; icon?: string | null }>(), { size: 64, icon: null })
const letters = computed(() => {
  const words = props.name.replace(/[^\p{L}\p{N} ]/gu, ' ').trim().split(/\s+/).filter(Boolean)
  return (words.length > 1 ? words[0][0] + words[1][0] : (words[0] ?? '?').slice(0, 2)).toUpperCase()
})
const pair = computed(() => {
  let h = 0
  for (const c of props.name) h = (h * 31 + c.charCodeAt(0)) >>> 0
  return (h % 6) + 1
})
</script>

<template>
  <span class="tile" :style="{ width: size + 'px', height: size + 'px', fontSize: size * 0.38 + 'px', color: `var(--tile-${pair})`, background: `var(--tile-${pair}-bg)` }" aria-hidden="true">
    <img v-if="icon" :src="icon" alt="" />
    <template v-else>{{ letters }}</template>
  </span>
</template>

<style scoped>
.tile { display: inline-grid; place-items: center; flex: none; border-radius: 12px; font-weight: 700; letter-spacing: -.02em; border: 1px solid var(--border); font-family: var(--font); }
img { width: 62%; height: 62%; }
</style>
