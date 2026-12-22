// You, the Oddity key and gateway, autostart. The rules (odd_… only, URL
// checks, where things are saved) live in psi-core; this store mirrors them.
import { defineStore } from 'pinia'
import { ref } from 'vue'
import { backend } from '../lib/api'
import type { OdditySettings } from '../lib/types'

const load = <T>(k: string, d: T): T => { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) as T : d } catch { return d } }

export const useSettings = defineStore('settings', () => {
  const userName = ref<string>(load('psi.name', 'KAKAROT'))
  const keyPrefix = ref<string | null>(null)
  const oddity = ref<OdditySettings>({ baseUrl: '', model: '' })
  const autostart = ref(false)
  const error = ref<string | null>(null)

  async function init() {
    const api = await backend
    keyPrefix.value = (await api.oddityStatus()).keyPrefix
    oddity.value = await api.odditySettings()
    // v1 kept the gateway URL in localStorage: hand it to psi-core once.
    const old = load<string | null>('psi.oddity', null)
    if (old && old !== oddity.value.baseUrl) await saveOddity({ ...oddity.value, baseUrl: old })
    try { localStorage.removeItem('psi.oddity') } catch { /* ignore */ }
    autostart.value = await api.autostart().catch(() => false)
  }

  /** Saves the key in the OS keychain; psi-core refuses anything but odd_… keys. */
  async function setKey(k: string): Promise<boolean> {
    const api = await backend
    try { error.value = null; await api.setOddityKey(k) } catch (e) { error.value = String(e); return false }
    keyPrefix.value = (await api.oddityStatus()).keyPrefix
    return true
  }
  async function saveOddity(s: OdditySettings) {
    try { error.value = null; await (await backend).setOdditySettings(s); oddity.value = { ...s } } catch (e) { error.value = String(e) }
  }
  const testModels = async () => (await backend).oddityModels(oddity.value.baseUrl)
  function setName(n: string) { userName.value = n; try { localStorage.setItem('psi.name', JSON.stringify(n)) } catch { /* ignore */ } }
  async function setAutostart(on: boolean) {
    try { error.value = null; await (await backend).setAutostart(on); autostart.value = on } catch (e) { error.value = String(e) }
  }

  return { userName, keyPrefix, oddity, autostart, error, init, setKey, saveOddity, testModels, setName, setAutostart }
})
