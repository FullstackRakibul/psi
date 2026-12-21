<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'
import { useApp } from '../stores/app'
import Composer from './Composer.vue'
import Timeline from './Timeline.vue'

const app = useApp()
const feed = ref<HTMLElement | null>(null)
watch(() => JSON.stringify(app.timeline).length, () => nextTick(() => { if (feed.value) feed.value.scrollTop = feed.value.scrollHeight }))
</script>

<template>
  <section class="sess">
    <header class="h">
      <span class="star">✳</span>
      <h2>{{ app.current?.title }}</h2>
      <span class="dim">{{ app.agentName(app.current?.agent ?? '') }}</span>
      <button v-if="app.current" class="chip" @click="app.markDone(app.current.id, app.current.status !== 'done')">{{ app.current.status === 'done' ? 'Reopen' : 'Mark done' }}</button>
    </header>
    <div ref="feed" class="feed scroll" aria-live="polite"><Timeline v-if="app.currentId" :session-id="app.currentId" /></div>
    <div class="foot"><Composer /></div>
  </section>
</template>

<style scoped>
.sess { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.h { display: flex; align-items: center; gap: 10px; padding: 10px 84px 10px 48px; border-bottom: 1px solid var(--line); }
.h h2 { margin: 0; font-size: 15px; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.star { color: var(--star); }
.feed { flex: 1; }
.foot { padding: 8px 16px 14px; }
</style>
