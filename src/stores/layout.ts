// The shell's own state: sidebar rail, live panel, folded sidebar groups, window width.
// Everything here is remembered between starts (localStorage lives in the app's webview).
import { defineStore } from 'pinia'
import { computed, reactive, ref, watch } from 'vue'

export type Group = 'views' | 'sessions' | 'folders' | 'teams'
const KEY = 'psi.layout'

interface Saved { rail: boolean; live: boolean; open: Record<Group, boolean> }
const DEFAULTS: Saved = { rail: false, live: true, open: { views: true, sessions: true, folders: true, teams: false } }

function load(): Saved {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Saved> | null
    return { ...DEFAULTS, ...v, open: { ...DEFAULTS.open, ...(v?.open ?? {}) } }
  } catch { return { ...DEFAULTS, open: { ...DEFAULTS.open } } }
}

export const useLayout = defineStore('layout', () => {
  const s = load()
  const rail = ref(s.rail)
  const live = ref(s.live)
  const open = reactive({ ...s.open })
  const width = ref(typeof innerWidth === 'number' ? innerWidth : 1440)
  if (typeof addEventListener === 'function') addEventListener('resize', () => { width.value = innerWidth })

  /** Below 980 px the sidebar is always a rail and the live panel floats over the page. */
  const narrow = computed(() => width.value < 980)
  /** Below 640 px the views move to a glass bar at the bottom. */
  const phone = computed(() => width.value < 640)
  /** Below 980 px the full sidebar opens as a drawer over the page (Sessions stay reachable). */
  const drawer = ref(false)
  const isRail = computed(() => rail.value || narrow.value)
  /** On a narrow window the live panel starts closed, whatever was saved. */
  const overlayOpen = ref(false)
  const liveShown = computed(() => (narrow.value ? overlayOpen.value : live.value))

  function toggleRail() { if (narrow.value) drawer.value = !drawer.value; else rail.value = !rail.value }
  watch(narrow, n => { if (!n) drawer.value = false })
  function toggleLive() { if (narrow.value) overlayOpen.value = !overlayOpen.value; else live.value = !live.value }
  function toggle(g: Group) { open[g] = !open[g] }

  watch([rail, live, open], () => {
    try { localStorage.setItem(KEY, JSON.stringify({ rail: rail.value, live: live.value, open: { ...open } })) } catch { /* storage may be blocked */ }
  }, { deep: true })

  return { rail, live, open, width, narrow, phone, drawer, isRail, overlayOpen, liveShown, toggleRail, toggleLive, toggle }
})
