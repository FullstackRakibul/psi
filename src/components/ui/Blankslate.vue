<script setup lang="ts">
// Primer Blankslate: a 72 px icon, a heading, one line, and an action slot.
defineProps<{ icon: string; title: string; text?: string }>()
</script>

<template>
  <div class="bs fade">
    <div class="ic" aria-hidden="true">{{ icon }}</div>
    <h2>{{ title }}</h2>
    <p v-if="text">{{ text }}</p>
    <div v-if="$slots.default" class="act"><slot /></div>
  </div>
</template>

<style scoped>
.bs { display: grid; justify-items: center; text-align: center; gap: 8px; padding: 48px 24px; max-width: 560px; margin: 0 auto; }
.ic { font-size: 72px; line-height: 1; color: var(--faint); width: 72px; height: 72px; display: grid; place-items: center; }
h2 { margin: 8px 0 0; font-size: 24px; font-weight: 600; }
p { margin: 0; color: var(--muted); font-size: 14px; }
.act { margin-top: 12px; display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; }
</style>
