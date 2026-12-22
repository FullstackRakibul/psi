<script setup lang="ts">
// Home: the greeting, one-key setup until a key and a folder exist, then the composer.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useSettings } from '../stores/settings'
import { useAgents } from '../stores/agents'
import Composer from './Composer.vue'
import Button from './ui/Button.vue'

const app = useApp()
const set = useSettings()
const key = ref('')
const ideas = ['Explain this project', 'Update the contact page leadership list', 'Find unused components']
const setup = computed(() => !set.keyPrefix || !app.primary)
async function saveKey() { if (await set.setKey(key.value)) { key.value = ''; void useAgents().checkAll() } }
</script>

<template>
  <section class="home">
    <div class="mid">
      <h1>What are we building, {{ set.userName }}?</h1>
      <div v-if="setup" class="setup fade">
        <h2>Set up in one minute</h2>
        <ol>
          <li :class="{ done: set.keyPrefix }">
            <b>Your Oddity key.</b> One <code>odd_…</code> key reaches every model; provider keys never touch this laptop.
            <form v-if="!set.keyPrefix" class="row" @submit.prevent="saveKey">
              <input v-model="key" type="password" placeholder="odd_…" aria-label="Oddity key" autocomplete="off" />
              <Button type="submit" variant="primary" :disabled="!key.trim()">Save to keychain</Button>
            </form>
            <span v-else class="ok">✓ {{ set.keyPrefix }} <span class="dim">· or skip it and use an agent's own sign-in</span></span>
            <p v-if="set.error" class="minus">{{ set.error }}</p>
          </li>
          <li :class="{ done: app.primary }">
            <b>A project folder.</b> Agents only ever see the folders you include. Add more later, from any drive.
            <div v-if="!app.primary" class="row"><Button variant="primary" @click="app.addFolder()">＋ Add folder</Button></div>
            <span v-else class="ok">✓ {{ app.primary.label }}</span>
          </li>
          <li><b>Pick an agent</b> below and say what you want.</li>
        </ol>
      </div>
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
.setup { border: 1px solid var(--border); border-radius: var(--radius); background: var(--subtle); padding: 16px 20px; }
h2 { margin: 0 0 8px; font-size: 16px; }
ol { margin: 0; padding-left: 20px; display: grid; gap: 12px; font-size: 14px; }
li.done { color: var(--muted); }
.row { display: flex; gap: 8px; margin-top: 8px; }
.row input { flex: 1; height: 32px; padding: 0 10px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); color: var(--fg); }
.ok { display: block; margin-top: 4px; color: var(--primary); font-weight: 600; font-size: 13px; }
.ok .dim { font-weight: 400; }
.minus { margin: 6px 0 0; font-size: 13px; }
.ideas { display: flex; flex-wrap: wrap; gap: 6px; justify-content: center; }
.ideas .chip { border: 1px solid var(--line); border-radius: 99px; padding: 4px 12px; }
</style>
