// Which top-level view is showing. Remembered between starts.
import { defineStore } from 'pinia'
import { ref } from 'vue'

export type Tab = 'pencil' | 'changes' | 'context' | 'sovereign' | 'agents' | 'settings'
export type ChangesTab = 'files' | 'commits'
export const TABS: Tab[] = ['pencil', 'changes', 'context', 'sovereign', 'agents', 'settings']

/** "chat" was the Pencil view's old name. */
function parse(v: string | null): Tab {
  if (v === 'chat') return 'pencil'
  return TABS.includes(v as Tab) ? (v as Tab) : 'pencil'
}

export const useNav = defineStore('nav', () => {
  const asked = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('tab') : null
  const saved = asked ?? (() => { try { return localStorage.getItem('psi.tab') } catch { return null } })()
  const tab = ref<Tab>(parse(saved))
  const changesTab = ref<ChangesTab>('files')
  function go(t: Tab) {
    tab.value = t
    try { localStorage.setItem('psi.tab', t) } catch { /* storage may be blocked */ }
  }
  return { tab, changesTab, go }
})
