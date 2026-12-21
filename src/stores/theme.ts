// Light · Dracula · System. System follows the OS: light → GitHub Light, dark → Dracula.
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

export type ThemeChoice = 'light' | 'dracula' | 'system'
const KEY = 'psi.theme'

export const useTheme = defineStore('theme', () => {
  const stored = (() => { try { return localStorage.getItem(KEY) } catch { return null } })()
  const choice = ref<ThemeChoice>(stored === 'light' || stored === 'dracula' ? stored : 'system')
  const media = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null
  const osDark = ref(media?.matches ?? false)
  media?.addEventListener('change', e => { osDark.value = e.matches; apply() })

  const active = computed<'light' | 'dracula'>(() => (choice.value === 'system' ? (osDark.value ? 'dracula' : 'light') : choice.value))
  function apply() { document.documentElement.dataset.theme = active.value }
  function set(c: ThemeChoice) {
    choice.value = c
    try { localStorage.setItem(KEY, c) } catch { /* storage may be blocked */ }
    apply()
  }
  apply()
  return { choice, active, set }
})
