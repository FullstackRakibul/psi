// The top-level views, in sidebar order. Counts are filled in by the sidebar.
import type { IconName } from '../components/ui/Icon.vue'
import type { Tab } from '../stores/nav'

export interface ViewItem { id: Tab; label: string; icon: IconName }

export const VIEWS: ViewItem[] = [
  { id: 'pencil', label: 'Pencil', icon: 'pen' },
  { id: 'changes', label: 'Changes', icon: 'diff' },
  { id: 'context', label: 'Context', icon: 'book' },
  { id: 'sovereign', label: 'Sovereign', icon: 'crown' },
  { id: 'agents', label: 'Agents', icon: 'agents' },
  { id: 'settings', label: 'Settings', icon: 'gear' },
]
