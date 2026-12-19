<script setup lang="ts">
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'

const app = useApp()
const key = ref('')
const models = ref<string[] | null>(null)
const msg = ref('')
const canon = computed(() => ['AGENTS.md', 'CLAUDE.md', '.gemini/settings.json'].map(p => ({ p, ok: app.tree.some(e => e.path === p) })))

async function saveKey() { await app.setKey(key.value); key.value = ''; msg.value = app.error ?? 'Saved to the OS keychain.' }
async function test() { try { models.value = await app.testModels(); msg.value = '' } catch (e) { msg.value = String(e) } }
</script>

<template>
  <section class="pv scroll">
    <h2>Customizations</h2>

    <h3>You</h3>
    <label class="f">Name on the home screen <input :value="app.userName" @change="app.setName(($event.target as HTMLInputElement).value)" /></label>

    <h3>Oddity gateway</h3>
    <p class="muted">Only your <code>odd_…</code> key lives on this computer, in the OS keychain. Claude, Gemini, GPT and DeepSeek keys stay on the Oddity server.</p>
    <label class="f">Base URL <input class="mono" :value="app.oddityUrl" @change="app.setOddityUrl(($event.target as HTMLInputElement).value)" /></label>
    <form class="f row" @submit.prevent="saveKey">
      <input v-model="key" type="password" placeholder="odd_…" aria-label="Oddity key" autocomplete="off" />
      <button class="btn pri" :disabled="!key">Save key</button>
      <button type="button" class="btn" @click="test">Test models</button>
    </form>
    <p class="dim">Current key: {{ app.keyPrefix ?? 'none' }} {{ msg }}</p>
    <p v-if="models" class="models"><code v-for="m in models" :key="m">{{ m }}</code></p>

    <h3>Agents</h3>
    <p class="muted">Anything that speaks ACP over stdio. Edit <code>agents.json</code> in the app data folder to add more.</p>
    <div v-for="a in app.agents" :key="a.id" class="agent"><b>{{ a.name }}</b><code>{{ a.command }} {{ a.args.join(' ') }}</code></div>

    <h3>Instruction canon</h3>
    <p class="muted">One Pandoc Markdown rulebook that every agent reads.</p>
    <div v-for="c in canon" :key="c.p" class="agent"><b :class="c.ok ? 'plus' : 'minus'">{{ c.ok ? '✓' : '✕' }}</b><code>{{ c.p }}</code><span class="dim">{{ c.p === 'AGENTS.md' ? 'the rulebook' : c.p === 'CLAUDE.md' ? 'one line: @AGENTS.md' : '"contextFileName": "AGENTS.md"' }}</span></div>
  </section>
</template>

<style scoped>
.pv { flex: 1; padding: 24px; max-width: 860px; width: 100%; margin: 0 auto; }
h2 { margin: 0; } h3 { margin: 22px 0 6px; font-size: 15px; }
.f { display: grid; gap: 4px; font-size: 13px; color: var(--mut); margin: 8px 0; }
.f input { background: var(--card); border: 1px solid var(--line); border-radius: 6px; padding: 7px 9px; color: var(--ink); }
.row { display: flex; gap: 6px; } .row input { flex: 1; }
.agent { display: flex; gap: 10px; align-items: baseline; border: 1px solid var(--line); background: var(--card); border-radius: 8px; padding: 8px 12px; margin: 6px 0; flex-wrap: wrap; }
.models { display: flex; flex-wrap: wrap; gap: 6px; } .models code { background: var(--el); padding: 2px 8px; border-radius: 5px; }
</style>
