// Light · Dark · System. System follows the OS: light → Light (white), dark → Dark (black).
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'

export type ThemeChoice = 'light' | 'dark' | 'system'
export type ThemeName = 'light' | 'dark'
const KEY = 'psi.theme'

/** Stored and URL values; the old "dracula" choice is read as Dark. */
function parse(v: string | null): ThemeChoice {
  if (v === 'dracula') return 'dark'
  return v === 'light' || v === 'dark' ? v : 'system'
}

export const useTheme = defineStore('theme', () => {
  const stored = (() => { try { return localStorage.getItem(KEY) } catch { return null } })()
  // ?theme=light|dark in the URL wins for this page (README screenshots).
  const asked = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('theme') : null
  const choice = ref<ThemeChoice>(parse(asked ?? stored))
  const media = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null
  const osDark = ref(media?.matches ?? false)
  media?.addEventListener('change', e => { osDark.value = e.matches; apply() })

  const active = computed<ThemeName>(() => (choice.value === 'system' ? (osDark.value ? 'dark' : 'light') : choice.value))
  function apply() { document.documentElement.dataset.theme = active.value }
  function set(c: ThemeChoice) {
    choice.value = c
    try { localStorage.setItem(KEY, c) } catch { /* storage may be blocked */ }
    apply()
  }
  apply()
  return { choice, active, set }
})
