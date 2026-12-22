<script setup lang="ts">
// Quick chat (Ctrl+Shift+Space): one line to the current agent from anywhere.
// Enter hands the text to the main window, which starts the chat; Esc hides.
import { onMounted, onUnmounted, ref } from 'vue'
import { backend } from '../lib/api'
import { useTheme } from '../stores/theme'
import AgentTile from '../components/ui/AgentTile.vue'

useTheme()
const text = ref('')
const box = ref<HTMLTextAreaElement | null>(null)
const agent = (() => { try { return JSON.parse(localStorage.getItem('psi.agent') ?? '"pandulipi"') as string } catch { return 'pandulipi' } })()

async function send() {
  const t = text.value.trim(); if (!t) return
  text.value = ''
  await (await backend).quickSend(t)
}
async function hide() { text.value = ''; await (await backend).quickHide() }
function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') { e.preventDefault(); void hide() }
  if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void send() }
}
const focus = () => box.value?.focus()
onMounted(() => { focus(); addEventListener('focus', focus) })
onUnmounted(() => removeEventListener('focus', focus))
</script>

<template>
  <main class="quick" data-tauri-drag-region>
    <header data-tauri-drag-region><span class="logo" aria-hidden="true">Ψ</span> Quick chat <span class="dim">· Enter sends to the main window · Esc hides</span></header>
    <div class="row">
      <AgentTile :name="agent" :size="40" />
      <textarea ref="box" v-model="text" rows="3" :placeholder="`Ask ${agent}…`" aria-label="Message" @keydown="onKey" />
    </div>
  </main>
</template>

<style scoped>
.quick { height: 100%; display: flex; flex-direction: column; gap: 10px; padding: 12px 16px; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius); box-sizing: border-box; }
header { font-size: 13px; font-weight: 600; display: flex; align-items: center; gap: 6px; user-select: none; }
.logo { color: var(--accent); font-size: 20px; }
.dim { color: var(--faint); font-weight: 400; }
.row { flex: 1; display: flex; gap: 12px; align-items: flex-start; }
textarea { flex: 1; height: 100%; resize: none; border: 1px solid var(--border); border-radius: var(--radius); background: var(--subtle); color: var(--fg); padding: 8px 10px; font-size: 15px; outline: none; }
textarea:focus { border-color: var(--accent); }
</style>
