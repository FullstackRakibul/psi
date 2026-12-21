// One interface, two backends: the real Rust core inside Tauri, and a mock for
// `npm run dev` in a normal browser, so the UI can be designed without Rust.

import type { AcpEvent, AgentList, Decision, CommitDetail, DiffLine, Entry, FileChange, LogPage, PermMode, RefsInfo, RootPatch, RootView, Session, StatusInfo } from './types'
import { mock } from './mock'

export type OpenTarget = 'vscode' | 'terminal' | 'explorer' | 'reveal' | 'browser'

export interface Backend {
  readonly real: boolean
  pickFolder(): Promise<string | null>
  /** Folders in the context. Every change returns the new list. */
  listRoots(): Promise<RootView[]>
  addRoot(path: string, role?: string): Promise<RootView[]>
  /** Takes a folder out of the context; never deletes files. */
  removeRoot(id: string): Promise<RootView[]>
  updateRoot(id: string, patch: RootPatch): Promise<RootView[]>
  /** Entries of every included folder. File paths below are absolute. */
  tree(): Promise<Entry[]>
  readFile(path: string): Promise<string>
  saveFile(path: string, content: string): Promise<void>
  renamePath(from: string, to: string): Promise<void>
  deletePath(path: string): Promise<void>
  openIn(target: OpenTarget, path?: string, url?: string): Promise<void>
  trackChanges(root: string): Promise<void>
  changes(): Promise<FileChange[]>
  fileDiff(path: string): Promise<DiffLine[]>
  revertFile(path: string): Promise<void>
  /** Git view, read side (git2). `all`: every branch; otherwise HEAD only. Pages of 300. */
  gitLog(root: string, all: boolean, skip: number): Promise<LogPage>
  gitRefs(root: string): Promise<RefsInfo>
  gitStatus(root: string): Promise<StatusInfo>
  gitCommitDetail(root: string, id: string): Promise<CommitDetail>
  /** `path` relative to the root. */
  gitCommitDiff(root: string, id: string, path: string): Promise<DiffLine[]>
  /** `refresh` fetches the ACP Registry even when the saved copy is fresh. */
  listAgents(refresh: boolean): Promise<AgentList>
  /** Only on the user's click; binaries must match the registry's sha256. */
  installAgent(id: string): Promise<AgentList>
  uninstallAgent(id: string): Promise<AgentList>
  listSessions(): Promise<Session[]>
  createSession(title: string, agent: string): Promise<Session>
  updateSession(id: string, title?: string, status?: string): Promise<void>
  sessionMessages(id: string): Promise<[string, any][]>
  saveMessage(id: string, role: string, body: unknown): Promise<void>
  setPolicy(mode: PermMode): Promise<void>
  prompt(sessionId: string, agentId: string, text: string, onEvent: (e: AcpEvent) => void): Promise<string>
  cancel(sessionId: string): Promise<void>
  /** `null` dismisses the card. */
  answerPermission(requestId: string, decision: Decision | null): Promise<boolean>
  oddityStatus(): Promise<{ keyPrefix: string | null }>
  setOddityKey(key: string): Promise<void>
  oddityModels(baseUrl: string): Promise<string[]>
}

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

async function tauriBackend(): Promise<Backend> {
  const { invoke, Channel } = await import('@tauri-apps/api/core')
  const { open } = await import('@tauri-apps/plugin-dialog')
  return {
    real: true,
    pickFolder: async () => { const r = await open({ directory: true, multiple: false }); return typeof r === 'string' ? r : null },
    listRoots: () => invoke('list_roots'),
    addRoot: (path, role) => invoke('add_root', { path, role: role ?? null }),
    removeRoot: id => invoke('remove_root', { id }),
    updateRoot: (id, patch) => invoke('update_root', { id, patch }),
    tree: () => invoke('tree'),
    readFile: path => invoke('read_file', { path }),
    saveFile: (path, content) => invoke('save_file', { path, content }),
    renamePath: (from, to) => invoke('rename_path', { from, to }),
    deletePath: path => invoke('delete_path', { path }),
    openIn: (target, path, url) => invoke('open_in', { target, path: path ?? null, url: url ?? null }),
    trackChanges: root => invoke('track_changes', { root }),
    changes: () => invoke('changes'),
    fileDiff: path => invoke('file_diff', { path }),
    revertFile: path => invoke('revert_file', { path }),
    gitLog: (root, all, skip) => invoke('git_log', { root, all, skip }),
    gitRefs: root => invoke('git_refs', { root }),
    gitStatus: root => invoke('git_status', { root }),
    gitCommitDetail: (root, id) => invoke('git_commit_detail', { root, id }),
    gitCommitDiff: (root, id, path) => invoke('git_commit_diff', { root, id, path }),
    listAgents: refresh => invoke('list_agents', { refresh }),
    installAgent: id => invoke('install_agent', { id }),
    uninstallAgent: id => invoke('uninstall_agent', { id }),
    listSessions: () => invoke('list_sessions'),
    createSession: (title, agent) => invoke('create_session', { title, agent }),
    updateSession: (id, title, status) => invoke('update_session', { id, title: title ?? null, status: status ?? null }),
    sessionMessages: id => invoke('session_messages', { id }),
    saveMessage: (id, role, body) => invoke('save_message', { id, role, body }),
    setPolicy: mode => invoke('set_policy', { mode }),
    prompt: (sessionId, agentId, text, onEvent) => {
      const ch = new Channel<AcpEvent>()
      ch.onmessage = onEvent
      return invoke('agent_prompt', { sessionId, agentId, text, onEvent: ch })
    },
    cancel: sessionId => invoke('cancel_prompt', { sessionId }),
    answerPermission: (requestId, decision) => invoke('answer_permission', { requestId, decision }),
    oddityStatus: () => invoke('oddity_status'),
    setOddityKey: key => invoke('set_oddity_key', { key }),
    oddityModels: baseUrl => invoke('oddity_models', { baseUrl }),
  }
}

export const backend: Promise<Backend> = inTauri ? tauriBackend() : Promise.resolve(mock)
