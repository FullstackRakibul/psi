// Shapes shared with the Rust side (psi-core serialises them in camelCase).

export interface Entry { path: string; isDir: boolean; locked: boolean }
export interface WorkspaceInfo { name: string; root: string; tracked: boolean; tree: Entry[] }
export interface FileChange { path: string; status: 'A' | 'M' | 'D'; added: number; deleted: number }
export interface DiffLine { kind: ' ' | '+' | '-'; old: number | null; new: number | null; text: string }
export interface Session {
  id: string; project: string; title: string; agent: string
  status: 'active' | 'done'; created: number; updated: number; added: number; deleted: number
}
export interface AgentConfig { id: string; name: string; command: string; args: string[] }
export type PermMode = 'ask' | 'auto' | 'read'

/** ACP permission option, as the agent sends it. */
export interface PermOption { optionId: string; name: string; kind: string }

/** Events from psi-core's AcpEvent enum. */
export type AcpEvent =
  | { type: 'update'; sessionId: string; update: Record<string, any> }
  | { type: 'permission'; requestId: string; params: Record<string, any> }
  | { type: 'fileRead'; path: string }
  | { type: 'fileWritten'; path: string }
  | { type: 'refused'; path: string; reason: string }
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
