// One interface, two backends: the real Rust core inside Tauri, and a mock for
// `npm run dev` in a normal browser, so the UI can be designed without Rust.

import type { AcpEvent, AgentList, Connection, Decision, OdditySettings, Ready, TermOut, CommitDetail, DiffLine, Entry, FileChange, LogPage, PermMode, RefsInfo, OutsideFile, RootPatch, RootView, Session, SovereignView, StagedFile, StatusInfo } from './types'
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
  /** Staged writes of a session (Ask mode): nothing is on disk until approve. */
  stagedList(sessionId: string): Promise<StagedFile[]>
  stagedDiff(sessionId: string, path: string): Promise<DiffLine[]>
  /** Saves through the guard; returns the saved paths. `null` means every file. */
  stagedApprove(sessionId: string, paths: string[] | null): Promise<string[]>
  stagedDiscard(sessionId: string, paths: string[] | null): Promise<number>
  /** "Written outside review": files the agent changed with its own tools. */
  outsideList(sessionId: string): Promise<OutsideFile[]>
  outsideRevert(sessionId: string, path: string): Promise<void>
  outsideKeep(sessionId: string, paths: string[] | null): Promise<number>
  /** Stop the session's agent process (its staged files go with it). */
  stopAgent(sessionId: string): Promise<void>
  /** Sovereign view: routing, models with reasons, skills. Each change returns the view again. */
  sovereignView(): Promise<SovereignView>
  setRoute(role: string, agent: string, model: string): Promise<SovereignView>
  setBudget(budget: number): Promise<SovereignView>
  toggleSkill(id: string, on: boolean): Promise<SovereignView>
  createStarterSkills(): Promise<SovereignView>
  /** A yes/no question in a native dialog. */
  confirm(message: string, title: string, ok: string): Promise<boolean>
  oddityStatus(): Promise<{ keyPrefix: string | null }>
  setOddityKey(key: string): Promise<void>
  oddityModels(baseUrl: string): Promise<string[]>
  odditySettings(): Promise<OdditySettings>
  setOdditySettings(s: OdditySettings): Promise<void>
  /** Can the agent start now? If not, the exact reason (missing Node, no key, no route, …). */
  agentReady(id: string): Promise<Ready>
  /** For agents that offer both routes. */
  setConnection(id: string, connection: Connection): Promise<Ready>
  /** Run one of the agent's own sign-in methods for this chat. */
  signIn(sessionId: string, methodId: string): Promise<void>
  /** Terminal mode: returns the terminal id. */
  termStart(agentId: string, cols: number, rows: number, onOut: (o: TermOut) => void): Promise<string>
  termWrite(id: string, data: string): Promise<void>
  termResize(id: string, cols: number, rows: number): Promise<void>
  termStop(id: string): Promise<void>
  /** Quick chat window → main window. */
  quickSend(text: string): Promise<void>
  quickHide(): Promise<void>
  onQuickSend(f: (text: string) => void): Promise<void>
  autostart(): Promise<boolean>
  setAutostart(on: boolean): Promise<void>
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
    stagedList: sessionId => invoke('staged_list', { sessionId }),
    stagedDiff: (sessionId, path) => invoke('staged_diff', { sessionId, path }),
    stagedApprove: (sessionId, paths) => invoke('staged_approve', { sessionId, paths }),
    stagedDiscard: (sessionId, paths) => invoke('staged_discard', { sessionId, paths }),
    outsideList: sessionId => invoke('outside_list', { sessionId }),
    outsideRevert: (sessionId, path) => invoke('outside_revert', { sessionId, path }),
    outsideKeep: (sessionId, paths) => invoke('outside_keep', { sessionId, paths }),
    stopAgent: sessionId => invoke('stop_agent', { sessionId }),
    sovereignView: () => invoke('sovereign_view'),
    setRoute: (role, agent, model) => invoke('sovereign_set_route', { role, agent, model }),
    setBudget: budget => invoke('sovereign_set_budget', { budget }),
    toggleSkill: (id, on) => invoke('skill_toggle', { id, on }),
    createStarterSkills: () => invoke('skills_create_starter'),
    confirm: async (message, title, okLabel) => (await import('@tauri-apps/plugin-dialog')).ask(message, { title, kind: 'warning', okLabel, cancelLabel: 'Cancel' }),
    oddityStatus: () => invoke('oddity_status'),
    setOddityKey: key => invoke('set_oddity_key', { key }),
    oddityModels: baseUrl => invoke('oddity_models', { baseUrl }),
    odditySettings: () => invoke('oddity_settings'),
    setOdditySettings: settings => invoke('set_oddity_settings', { settings }),
    agentReady: id => invoke('agent_ready', { id }),
    setConnection: (id, connection) => invoke('set_connection', { id, connection }),
    signIn: (sessionId, methodId) => invoke('agent_sign_in', { sessionId, methodId }),
    termStart: (agentId, cols, rows, onOut) => {
      const ch = new Channel<TermOut>()
      ch.onmessage = onOut
      return invoke('term_start', { agentId, cols, rows, onEvent: ch })
    },
    termWrite: (id, data) => invoke('term_write', { id, data }),
    termResize: (id, cols, rows) => invoke('term_resize', { id, cols, rows }),
    termStop: id => invoke('term_stop', { id }),
    quickSend: text => invoke('quick_send', { text }),
    quickHide: () => invoke('quick_hide'),
    onQuickSend: async f => { const { listen } = await import('@tauri-apps/api/event'); await listen<string>('quick-send', e => f(e.payload)) },
    autostart: () => invoke('autostart_enabled'),
    setAutostart: on => invoke('set_autostart', { on }),
  }
}

export const backend: Promise<Backend> = inTauri ? tauriBackend() : Promise.resolve(mock)
