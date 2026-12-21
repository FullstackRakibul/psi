<script setup lang="ts">
// Bordered box with an optional subtle header row.
defineProps<{ title?: string }>()
</script>

<template>
  <section class="card">
    <header v-if="title || $slots.head" class="hd"><b v-if="title">{{ title }}</b><slot name="head" /></header>
    <div class="bd"><slot /></div>
  </section>
</template>

<style scoped>
.card { border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); overflow: hidden; }
.hd { display: flex; align-items: center; gap: 8px; padding: 10px 16px; background: var(--subtle); border-bottom: 1px solid var(--border); font-size: 14px; }
.bd { padding: 16px; }
</style>
