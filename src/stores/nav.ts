// Which top-level view is showing. Remembered between starts.
import { defineStore } from 'pinia'
import { ref } from 'vue'

export type Tab = 'chat' | 'changes' | 'agents' | 'context' | 'settings'
export type ChangesTab = 'files' | 'commits'
const TABS: Tab[] = ['chat', 'changes', 'agents', 'context', 'settings']

export const useNav = defineStore('nav', () => {
  const saved = (() => { try { return localStorage.getItem('psi.tab') } catch { return null } })()
  const tab = ref<Tab>(TABS.includes(saved as Tab) ? (saved as Tab) : 'chat')
  const changesTab = ref<ChangesTab>('files')
  function go(t: Tab) {
    tab.value = t
    try { localStorage.setItem('psi.tab', t) } catch { /* storage may be blocked */ }
  }
  return { tab, changesTab, go }
})
