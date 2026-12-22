<script setup lang="ts">
// Settings: you, appearance, the Oddity key and gateway, desktop, agents.json and the instruction canon.
import { computed, ref } from 'vue'
import { useApp } from '../stores/app'
import { useTheme, type ThemeChoice } from '../stores/theme'
import { useAgents } from '../stores/agents'
import { useSettings } from '../stores/settings'
import Card from '../components/ui/Card.vue'
import Button from '../components/ui/Button.vue'
import Label from '../components/ui/Label.vue'

const app = useApp()
const set = useSettings()
const ag = useAgents()
const custom = computed(() => ag.cards.filter(a => a.source === 'custom'))
const theme = useTheme()
const key = ref('')
const models = ref<string[] | null>(null)
const msg = ref('')
const canon = computed(() => ['AGENTS.md', 'CLAUDE.md', '.gemini/settings.json'].map(p => ({ p, ok: app.tree.some(e => e.rel === p) })))
const themes: { id: ThemeChoice; label: string; note: string }[] = [
  { id: 'light', label: 'Light', note: 'White' }, { id: 'dark', label: 'Dark', note: 'Black' }, { id: 'system', label: 'System', note: 'Follows the OS' },
]
async function saveKey() { const ok = await set.setKey(key.value); if (ok) key.value = ''; msg.value = ok ? 'Saved to the OS keychain.' : set.error ?? ''; void ag.checkAll() }
async function test() { try { models.value = await set.testModels(); msg.value = '' } catch (e) { msg.value = String(e) } }
async function saveOddity(patch: Partial<typeof set.oddity>) { await set.saveOddity({ ...set.oddity, ...patch }); void ag.checkAll() }
</script>

<template>
  <div class="set scroll">
    <h1>Settings</h1>
    <Card title="You">
      <label class="f">Name in the header <input :value="set.userName" @change="set.setName(($event.target as HTMLInputElement).value)" /></label>
    </Card>
    <Card title="Appearance">
      <div class="themes" role="radiogroup" aria-label="Theme">
        <button v-for="t in themes" :key="t.id" role="radio" :aria-checked="theme.choice === t.id" :class="{ on: theme.choice === t.id }" @click="theme.set(t.id)"><b>{{ t.label }}</b><span class="muted">{{ t.note }}</span></button>
      </div>
    </Card>
    <Card title="Oddity gateway">
      <p class="muted">Only your <code>odd_…</code> key lives on this computer, in the OS keychain. Provider keys stay on the Oddity server.</p>
      <label class="f">Gateway URL (OpenAI-compatible, ends in /v1) <input class="mono" :value="set.oddity.baseUrl" @change="saveOddity({ baseUrl: ($event.target as HTMLInputElement).value })" /></label>
      <form class="row" @submit.prevent="saveKey">
        <input v-model="key" type="password" placeholder="odd_…" aria-label="Oddity key" autocomplete="off" />
        <Button type="submit" variant="primary" :disabled="!key">Save key</Button>
        <Button @click="test">Test models</Button>
      </form>
      <p class="dim">Current key: <Label :tone="set.keyPrefix ? 'success' : 'default'">{{ set.keyPrefix ?? 'none' }}</Label> {{ msg }}</p>
      <label class="f">Default model, for agents whose route needs one (goose, Qwen Code, GitHub Copilot, aider)
        <input class="mono" :value="set.oddity.model" list="psi-models" placeholder="e.g. deepseek-chat — Test models lists what Oddity routes" @change="saveOddity({ model: ($event.target as HTMLInputElement).value.trim() })" />
      </label>
      <datalist id="psi-models"><option v-for="m in models ?? []" :key="m" :value="m" /></datalist>
      <p v-if="models" class="models"><button v-for="m in models" :key="m" class="chip" :class="{ on: m === set.oddity.model }" title="Use as default model" @click="saveOddity({ model: m })">{{ m }}</button></p>
      <p v-if="set.error" class="minus">{{ set.error }}</p>
    </Card>
    <Card title="Desktop">
      <label class="sw"><input type="checkbox" :checked="set.autostart" @change="set.setAutostart(!set.autostart)" /> Start psi pencil when I sign in (it waits in the tray)</label>
      <p class="dim">Quick chat from anywhere: <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>Space</kbd>, or the tray icon. Closing the window keeps psi in the tray; quit from the tray menu.</p>
    </Card>
    <Card title="Custom agents">
      <p class="muted">Edit <code>agents.json</code> in the app data folder to add an agent that is not in the registry.</p>
      <div v-for="a in custom" :key="a.id" class="item"><b>{{ a.name }}</b><code>{{ a.launch?.program }} {{ a.launch?.args.join(' ') }}</code></div>
    </Card>
    <Card title="Instruction canon">
      <p class="muted">One Markdown rulebook that every agent reads.</p>
      <div v-for="c in canon" :key="c.p" class="item"><b :class="c.ok ? 'plus' : 'minus'">{{ c.ok ? '✓' : '✕' }}</b><code>{{ c.p }}</code><span class="dim">{{ c.p === 'AGENTS.md' ? 'the rulebook' : c.p === 'CLAUDE.md' ? 'one line: @AGENTS.md' : '"contextFileName": "AGENTS.md"' }}</span></div>
    </Card>
  </div>
</template>

<style scoped>
.set { flex: 1; padding: 24px 32px 48px; display: grid; grid-auto-rows: max-content; gap: 16px; align-content: start; max-width: 920px; width: 100%; margin: 0 auto; }
h1 { margin: 0 0 4px; font-size: 28px; font-weight: 600; }
p { margin: 0 0 10px; }
.f { display: grid; gap: 4px; font-size: 13px; color: var(--muted); }
input:not([type='checkbox']) { background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius); padding: 0 10px; height: 32px; color: var(--fg); }
.row { display: flex; gap: 8px; margin: 10px 0; } .row input { flex: 1; }
.themes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
.themes button { display: grid; gap: 2px; text-align: left; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg); padding: 12px 14px; }
.themes button.on { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
.item { display: flex; gap: 10px; align-items: baseline; border-top: 1px solid var(--border); padding: 8px 0; flex-wrap: wrap; font-size: 13px; }
.models { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; } .models .chip { font: 12px var(--mono); border: 1px solid var(--border); } .models .chip.on { border-color: var(--primary); color: var(--primary); }
.sw { display: flex; gap: 8px; align-items: center; cursor: pointer; margin-bottom: 8px; }
.f + .f, .dim + .f { margin-top: 10px; }
</style>
