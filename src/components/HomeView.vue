<script setup lang="ts">
import { useApp } from '../stores/app'
import Composer from './Composer.vue'

const app = useApp()
const ideas = ['Explain this project', 'Update the contact page leadership list', 'Find unused components']
</script>

<template>
  <section class="home">
    <div class="mid">
      <h1>What are we building, {{ app.userName }}?</h1>
      <p v-if="!app.primary" class="muted">Add a folder first. Agents only ever see the folders you include.
        <button class="btn pri" @click="app.addFolder()">Add folder</button></p>
      <Composer home />
      <div v-if="app.primary" class="ideas">
        <button v-for="i in ideas" :key="i" class="chip" @click="app.send(i)">{{ i }}</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.home { flex: 1; display: grid; place-items: center; padding: 24px; overflow: auto; }
.mid { width: 100%; max-width: 900px; display: grid; gap: 18px; }
h1 { margin: 0; text-align: center; font-size: clamp(24px, 3vw, 32px); font-weight: 600; }
p { text-align: center; display: flex; gap: 10px; align-items: center; justify-content: center; }
.ideas { display: flex; flex-wrap: wrap; gap: 6px; justify-content: center; }
.ideas .chip { border: 1px solid var(--line); border-radius: 99px; padding: 4px 12px; }
</style>
