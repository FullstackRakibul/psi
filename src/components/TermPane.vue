<script setup lang="ts">
// Terminal mode: an xterm.js pane over psi-core's PTY, for agents without ACP.
// There are no review cards here, so Changes refreshes when the output settles.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { useTerm } from '../stores/term'
import { useApp } from '../stores/app'
import { useAgents } from '../stores/agents'
import AgentTile from './ui/AgentTile.vue'
import Button from './ui/Button.vue'
import Label from './ui/Label.vue'

const term = useTerm()
const app = useApp()
const name = computed(() => useAgents().cards.find(c => c.id === term.agentId)?.name ?? term.agentId ?? '')
const box = ref<HTMLDivElement | null>(null)
let xt: Terminal | null = null
let fit: FitAddon | null = null
let quiet: ReturnType<typeof setTimeout> | undefined
let seen: ResizeObserver | null = null

/** xterm.js colours from the theme tokens, so the pane follows Light and Dark. */
function colours() {
  const css = getComputedStyle(document.documentElement), v = (n: string) => css.getPropertyValue(n).trim()
  return { background: v('--subtle'), foreground: v('--fg'), cursor: v('--accent'), selectionBackground: v('--selected') }
}

async function begin() {
  if (!box.value) return
  xt?.dispose()
  xt = new Terminal({ fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--mono'), fontSize: 13, theme: colours(), cursorBlink: true })
  fit = new FitAddon(); xt.loadAddon(fit); xt.open(box.value); fit.fit()
  // Keystrokes, and xterm's own answers (e.g. the cursor position ConPTY asks for), go to the PTY.
  xt.onData(d => void term.write(d))
  xt.onResize(({ cols, rows }) => void term.resize(cols, rows))
  await term.start(xt.cols, xt.rows, o => {
    if (o.type === 'output') xt?.write(new Uint8Array(o.data))
    clearTimeout(quiet); quiet = setTimeout(() => void app.refreshChanges(), 800)
  })
  xt.focus()
}
async function restart() { await term.stop(); term.exited = false; await begin() }

onMounted(() => {
  void begin()
  seen = new ResizeObserver(() => fit?.fit()); if (box.value) seen.observe(box.value)
})
onUnmounted(() => { seen?.disconnect(); clearTimeout(quiet); xt?.dispose(); void term.stop() })
</script>

<template>
  <section class="tp">
    <header class="th">
      <AgentTile :name="name" :size="28" />
      <b>{{ name }}</b>
      <Label tone="done">Terminal mode</Label>
      <span class="dim">in {{ app.primary?.label }} · no review cards: every change shows in Changes and can be reverted</span>
      <span class="grow" />
      <Button v-if="term.exited" size="sm" @click="restart">Start again</Button>
      <Button size="sm" variant="danger" @click="term.close()">Close</Button>
    </header>
    <p v-if="term.error" class="err" role="alert">{{ term.error }}</p>
    <div ref="box" class="xt" />
  </section>
</template>

<style scoped>
.tp { flex: 1; min-height: 0; display: flex; flex-direction: column; margin: 48px 16px 16px; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
.th { display: flex; align-items: center; gap: 8px; padding: 8px 12px; background: var(--subtle); border-bottom: 1px solid var(--border); font-size: 13px; flex-wrap: wrap; }
.grow { flex: 1; }
.err { margin: 0; padding: 8px 12px; color: var(--danger); border-bottom: 1px solid var(--border); font-size: 13px; }
.xt { flex: 1; min-height: 0; padding: 6px; background: var(--subtle); }
</style>
