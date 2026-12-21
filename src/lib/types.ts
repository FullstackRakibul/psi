// Shapes shared with the Rust side (psi-core serialises them in camelCase).

/** `path` is absolute with `/` separators: the id of a file everywhere in the UI. */
export interface Entry { root: string; path: string; rel: string; isDir: boolean; locked: boolean }
/** A folder in the context. */
export interface RootView { id: string; path: string; label: string; role: string; included: boolean; readOnly: boolean; tracked: boolean }
export type RootPatch = Partial<Pick<RootView, 'label' | 'role' | 'included' | 'readOnly'>>
/** '?' marks an untracked file (Git view only; Changes shows it as 'A'). */
export interface FileChange {
  /** Relative to its repository; `abs` is the file's id. `root` and `abs` are empty in the Git view. */
  path: string; root: string; abs: string; status: 'A' | 'M' | 'D' | '?'; added: number; deleted: number
}
export interface DiffLine { kind: ' ' | '+' | '-'; old: number | null; new: number | null; text: string }
export interface Session {
  id: string; project: string; title: string; agent: string
  status: 'active' | 'done'; created: number; updated: number; added: number; deleted: number
}
export type Route = 'oddity' | 'own' | 'both'
export interface Launch { program: string; args: string[]; env: Record<string, string> }
/** One card of the Agents view, merged in psi-core (registry, starter table, agents.json, installs). */
export interface AgentCard {
  id: string; name: string; description: string; version: string | null; license: string; free: boolean; route: Route
  icon: string | null; website: string | null; source: 'registry' | 'starter' | 'custom'
  install: 'npx' | 'uvx' | 'binary' | 'manual' | 'unavailable'; installed: boolean; update: boolean
  selfApproves: boolean; terminal: boolean; hint: string | null; launch: Launch | null
}
export interface AgentList { cards: AgentCard[]; notice: string | null }
export type PermMode = 'ask' | 'auto' | 'read'
/** A review card's answer (psi-core's Decision). */
export type Decision = 'approve' | 'approveChat' | 'requestChanges' | 'deny'

/** ACP permission option, as the agent sends it. */
export interface PermOption { optionId: string; name: string; kind: string }

/** Events from psi-core's AcpEvent enum. */
export type AcpEvent =
  | { type: 'update'; sessionId: string; update: Record<string, any> }
  | { type: 'permission'; requestId: string; params: Record<string, any> }
  | { type: 'fileRead'; path: string }
  | { type: 'fileWritten'; path: string }
  | { type: 'refused'; path: string; reason: string }
  /** Once per chat: the agent wrote without asking; psi-core now limits it to git-tracked folders. */
  | { type: 'selfApproves' }
  | { type: 'stderr'; line: string }
  | { type: 'exited' }

export interface Step { id: string; title: string; status: 'pending' | 'in_progress' | 'completed' | 'failed'; detail?: string }

/** One row of a session timeline. */
export type Item =
  | { t: 'user'; text: string }
  | { t: 'agent'; text: string; done: boolean }
  | { t: 'thought'; text: string }
  | { t: 'steps'; steps: Step[]; open: boolean }
  | { t: 'perm'; requestId: string; params: Record<string, any>; answer?: string }
  | { t: 'note'; level: 'info' | 'warn' | 'error'; text: string }

export interface Tab { id: string; path: string; kind: 'file' | 'diff' }

// ----- Git view (psi-core git::log) -----
export interface CommitInfo { id: string; short: string; parents: string[]; author: string; email: string; time: number; summary: string; agent: boolean }
export interface LogPage { commits: CommitInfo[]; more: boolean }
export interface BranchInfo { name: string; id: string; current: boolean; remote: boolean; upstream: string | null; ahead: number; behind: number }
export interface TagInfo { name: string; id: string }
export interface StashInfo { index: number; message: string; id: string }
export type RepoState = 'clean' | 'merge' | 'rebase' | 'cherry-pick' | 'revert' | 'other'
export interface RefsInfo { head: string | null; headId: string | null; detached: boolean; branches: BranchInfo[]; tags: TagInfo[]; stashes: StashInfo[]; state: RepoState }
export interface StatusInfo { staged: FileChange[]; unstaged: FileChange[]; conflicted: string[] }
/** One git program run, as the command log shows it. */
export interface LogEntry { time: number; command: string; ok: boolean; stderr: string }
export interface CommitDetail { commit: CommitInfo; message: string; committer: string; commitTime: number; files: FileChange[] }
