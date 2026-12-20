// One interface, two backends: the real Rust core inside Tauri, and a mock for
// `npm run dev` in a normal browser, so the UI can be designed without Rust.

import type { AcpEvent, AgentConfig, CommitDetail, DiffLine, Entry, FileChange, LogPage, PermMode, RefsInfo, Session, StatusInfo, WorkspaceInfo } from './types'
import { mock } from './mock'

export type OpenTarget = 'vscode' | 'terminal' | 'explorer' | 'reveal' | 'browser'

export interface Backend {
  readonly real: boolean
  pickFolder(): Promise<string | null>
  openWorkspace(path: string): Promise<WorkspaceInfo>
  tree(): Promise<Entry[]>
  readFile(path: string): Promise<string>
  saveFile(path: string, content: string): Promise<void>
  renamePath(from: string, to: string): Promise<void>
  deletePath(path: string): Promise<void>
  openIn(target: OpenTarget, path?: string, url?: string): Promise<void>
  trackChanges(): Promise<void>
  changes(): Promise<FileChange[]>
  fileDiff(path: string): Promise<DiffLine[]>
  revertFile(path: string): Promise<void>
  /** Git view, read side (git2). `all`: every branch; otherwise HEAD only. Pages of 300. */
  gitLog(all: boolean, skip: number): Promise<LogPage>
  gitRefs(): Promise<RefsInfo>
  gitStatus(): Promise<StatusInfo>
  gitCommitDetail(id: string): Promise<CommitDetail>
  gitCommitDiff(id: string, path: string): Promise<DiffLine[]>
  listAgents(): Promise<AgentConfig[]>
  listSessions(): Promise<Session[]>
  createSession(title: string, agent: string): Promise<Session>
  updateSession(id: string, title?: string, status?: string): Promise<void>
  sessionMessages(id: string): Promise<[string, any][]>
  saveMessage(id: string, role: string, body: unknown): Promise<void>
  setPolicy(mode: PermMode): Promise<void>
  prompt(sessionId: string, agentId: string, text: string, onEvent: (e: AcpEvent) => void): Promise<string>
  cancel(sessionId: string): Promise<void>
  answerPermission(requestId: string, optionId: string | null): Promise<boolean>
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
    openWorkspace: path => invoke('open_workspace', { path }),
    tree: () => invoke('tree'),
    readFile: path => invoke('read_file', { path }),
    saveFile: (path, content) => invoke('save_file', { path, content }),
    renamePath: (from, to) => invoke('rename_path', { from, to }),
    deletePath: path => invoke('delete_path', { path }),
    openIn: (target, path, url) => invoke('open_in', { target, path: path ?? null, url: url ?? null }),
    trackChanges: () => invoke('track_changes'),
    changes: () => invoke('changes'),
    fileDiff: path => invoke('file_diff', { path }),
    revertFile: path => invoke('revert_file', { path }),
    gitLog: (all, skip) => invoke('git_log', { all, skip }),
    gitRefs: () => invoke('git_refs'),
    gitStatus: () => invoke('git_status'),
    gitCommitDetail: id => invoke('git_commit_detail', { id }),
    gitCommitDiff: (id, path) => invoke('git_commit_diff', { id, path }),
    listAgents: () => invoke('list_agents'),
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
    answerPermission: (requestId, optionId) => invoke('answer_permission', { requestId, optionId }),
    oddityStatus: () => invoke('oddity_status'),
    setOddityKey: key => invoke('set_oddity_key', { key }),
    oddityModels: baseUrl => invoke('oddity_models', { baseUrl }),
  }
}

export const backend: Promise<Backend> = inTauri ? tauriBackend() : Promise.resolve(mock)
