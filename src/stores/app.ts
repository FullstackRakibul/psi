import { defineStore } from 'pinia'
import { computed, reactive, ref } from 'vue'
import { backend, type Backend, type OpenTarget } from '../lib/api'
import { useNav } from './nav'
import { useAgents } from './agents'
import { useSettings } from './settings'
import { useTerm } from './term'
import { useStaged } from './staged'
import type { AcpEvent, Decision, Entry, FileChange, Item, PermMode, RootView, Session, Tab } from '../lib/types'
import { applyEvent } from '../lib/events'
import { fromStored, toStored } from '../lib/history'
import { folderActions } from './folders'

/** What the Chat view shows. The top-level tab lives in stores/nav.ts. */
type View = 'home' | 'session' | 'team'
export interface TeamMember { agentId: string; role: 'leader' | 'member'; sessionId?: string }
export interface Team { id: string; name: string; members: TeamMember[] }
type RightTab = 'changes' | 'files' | 'browser' | 'terminal'

const load = <T>(k: string, d: T): T => { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) as T : d } catch { return d } }
const keep = (k: string, v: unknown) => { try { localStorage.setItem(k, JSON.stringify(v)) } catch { /* storage may be blocked */ } }

export const useApp = defineStore('app', () => {
  let api!: Backend
  const ready = ref(false)
  const real = ref(false)
  /** Folders in the context; `primary` is the first included one (the agent's cwd). */
  const roots = ref<RootView[]>([])
  const tree = ref<Entry[]>([])
  const changes = ref<FileChange[]>([])
  const sessions = ref<Session[]>([])
  const agents = computed(() => useAgents().runnable)
  const items = reactive<Record<string, Item[]>>({})
  const running = reactive<Record<string, boolean>>({})
  const currentId = ref<string | null>(null)
  const view = ref<View>('home')
  const right = ref<RightTab>(load<RightTab>('psi.right', 'files') === 'changes' ? 'files' : load<RightTab>('psi.right', 'files'))
  const showSide = ref(true)
  const showRight = ref(false)
  const agentId = ref<string>(load('psi.agent', 'pandulipi'))
  const perm = ref<PermMode>(load('psi.perm', 'ask'))
  const tabs = ref<Tab[]>([])
  const activeTab = ref<string | null>(null)
  const texts = reactive<Record<string, { text: string; dirty: boolean }>>({})
  const error = ref<string | null>(null)
  const teams = ref<Team[]>(load('psi.teams', [{ id: 't1', name: 'kotha platform', members: [{ agentId: 'claude-acp', role: 'leader' }, { agentId: 'pandulipi', role: 'member' }] }]))
  // The seeded team once named its leader 'claude', an id no agent has: the registry's is 'claude-acp'.
  for (const m of teams.value.find(t => t.id === 't1')?.members ?? []) if (m.agentId === 'claude') m.agentId = 'claude-acp'
  const teamId = ref<string | null>(null)
  const teamTarget = ref(0)
  const teamLayout = ref<'grid' | 'single' | 'list'>('grid')
  const waking = ref(false)
  /** Text the file menu asks the composer to append ("Add to chat"). */
  const draftAppend = ref<string | null>(null)
  const openWith = ref<OpenTarget>(load('psi.openWith', 'vscode'))

  const included = computed(() => roots.value.filter(r => r.included))
  const primary = computed(() => included.value[0] ?? null)
  const rootOf = (abs: string) => roots.value.find(r => abs === r.path || abs.startsWith(r.path + '/')) ?? null
  /** "label/rel" for display; files are identified by absolute path. */
  const shortPath = (abs: string) => { const r = rootOf(abs); return r ? `${r.label}/${abs.slice(r.path.length + 1)}` : abs }
  const team = computed(() => teams.value.find(t => t.id === teamId.value) ?? null)
  const current = computed(() => sessions.value.find(s => s.id === currentId.value) ?? null)
  const timeline = computed(() => (currentId.value ? items[currentId.value] ?? [] : []))
  const agentName = (id: string) => agents.value.find(a => a.id === id)?.name ?? id

  async function guard<T>(p: Promise<T>): Promise<T | undefined> {
    try { error.value = null; return await p } catch (e) { error.value = String(e); return undefined }
  }

  async function init() {
    api = await backend
    real.value = api.real
    await useAgents().load()
    sessions.value = await api.listSessions()
    await useSettings().init()
    // Quick chat (Ctrl+Shift+Space) hands its text to this window.
    await api.onQuickSend(async t => { if (await newSession()) void send(t) })
    await api.setPolicy(perm.value)
    roots.value = await api.listRoots()
    // v1 kept one folder in localStorage: bring it into the context once.
    const last = load<string | null>('psi.folder', null)
    if (last && !roots.value.length) roots.value = (await guard(api.addRoot(last))) ?? []
    try { localStorage.removeItem('psi.folder') } catch { /* ignore */ }
    await refreshChanges()
    ready.value = true
  }

  async function refreshChanges() {
    tree.value = await api.tree()
    changes.value = (await guard(api.changes())) ?? []
  }

  const { addFolder, removeFolder, updateFolder, track } = folderActions({ api: () => api, roots, tabs, activeTab, guard, refreshChanges })

  // ----- tabs and files -----
  async function openFile(path: string, kind: Tab['kind'] = 'file') {
    const entry = tree.value.find(e => e.path === path)
    if (entry?.locked) { error.value = '.env files are never opened or sent to agents.'; return }
    const id = `${kind}:${path}`
    if (kind === 'file' && !(path in texts)) {
      const text = await guard(api.readFile(path)); if (text === undefined) return
      texts[path] = { text, dirty: false }
    }
    if (!tabs.value.some(t => t.id === id)) tabs.value.push({ id, path, kind })
    activeTab.value = id
  }
  function closeTab(id: string) {
    tabs.value = tabs.value.filter(t => t.id !== id)
    if (activeTab.value === id) activeTab.value = tabs.value.at(-1)?.id ?? null
  }
  function edit(path: string, text: string) { texts[path] = { text, dirty: true } }
  async function save(path: string) {
    const t = texts[path]; if (!t) return
    // Keep the dirty mark if the save failed: otherwise an agent write would reload the file over the unsaved text.
    const text = t.text
    try { error.value = null; await api.saveFile(path, text) } catch (e) { error.value = String(e); return }
    if (texts[path]?.text === text) texts[path].dirty = false
    await refreshChanges()
  }
  async function reloadFile(path: string) {
    if (!(path in texts) || texts[path].dirty) return
    const text = await guard(api.readFile(path)); if (text !== undefined) texts[path] = { text, dirty: false }
  }
  /** After staged files are saved: open tabs, the tree and Changes catch up. */
  async function afterSave() { for (const p of Object.keys(texts)) await reloadFile(p); await refreshChanges() }
  async function revert(path: string) { await guard(api.revertFile(path)); await reloadFile(path); await refreshChanges() }
  const fileDiff = (path: string) => api.fileDiff(path)
  async function renamePath(from: string, to: string) {
    if (!to || to === from) return
    if ((await guard(api.renamePath(from, to))) === undefined && error.value) return
    tabs.value = tabs.value.filter(t => t.path !== from && !t.path.startsWith(from + '/'))
    delete texts[from]; await refreshChanges()
  }
  async function deletePath(p: string) {
    if ((await guard(api.deletePath(p))) === undefined && error.value) return
    tabs.value = tabs.value.filter(t => t.path !== p && !t.path.startsWith(p + '/'))
    if (!tabs.value.some(t => t.id === activeTab.value)) activeTab.value = tabs.value.at(-1)?.id ?? null
    delete texts[p]; await refreshChanges()
  }
  async function openIn(target: OpenTarget, path?: string) {
    if (target !== 'reveal') { openWith.value = target; keep('psi.openWith', target) }
    await guard(api.openIn(target, path, target === 'browser' ? 'http://localhost:5173' : undefined))
  }
  function addToChat(path: string) { draftAppend.value = '@' + path + ' ' }

  // ----- sessions -----
  function setRight(t: RightTab) { right.value = t; showRight.value = true; keep('psi.right', t) }
  /** Asks first when the current session's staged files would be thrown away. */
  async function newSession() {
    if (!(await useStaged().okToDrop(currentId.value, 'Start a new session'))) return false
    currentId.value = null; view.value = 'home'; useNav().go('pencil'); return true
  }
  async function openSession(id: string) {
    currentId.value = id; view.value = 'session'; useNav().go('pencil')
    if (!items[id]) await loadItems(id)
    void useStaged().refresh(id)
  }
  async function setPerm(m: PermMode) { perm.value = m; keep('psi.perm', m); await api.setPolicy(m) }
  function setAgent(id: string) { agentId.value = id; keep('psi.agent', id) }
  /** Done also stops the session's agent: ask first when staged files would be lost. */
  async function markDone(id: string, done: boolean) {
    if (done && !(await useStaged().okToDrop(id, 'Stop the agent'))) return
    if (done) await api.stopAgent(id)
    await api.updateSession(id, undefined, done ? 'done' : 'active'); sessions.value = await api.listSessions()
  }

  /** Start a session from the home composer, or continue the current one. */
  async function send(text: string) {
    text = text.trim(); if (!text || !primary.value) return
    // Terminal-mode agents (aider, Crush) have no chat: open their terminal instead.
    if (!current.value && useAgents().cards.find(c => c.id === agentId.value)?.terminal) { useTerm().open(agentId.value); return }
    let s = current.value
    if (!s || view.value !== 'session') {
      const created = await guard(api.createSession(text.slice(0, 48), agentId.value)); if (!created) return
      sessions.value = await api.listSessions(); s = created; await openSession(s.id)
    }
    await sendTo(s, text)
  }
  /** `again`: resend after sign-in, without a second copy of the message. */
  async function sendTo(s: Session, text: string, again = false) {
    const sid = s.id, list = (items[sid] ??= [])
    if (!again) { list.push({ t: 'user', text }); await guard(api.saveMessage(sid, 'user', { text })) }
    const from = list.length
    running[sid] = true
    try {
      await api.prompt(sid, s.agent, text, e => onEvent(sid, e))
    } catch (e) {
      list.push({ t: 'note', level: 'error', text: String(e) })
    } finally {
      running[sid] = false
      // Keep the whole turn: every agent message, thought, tool step, note and review answer.
      const turn = list.slice(from)
      for (const it of turn) if (it.t === 'agent') it.done = true
      for (const it of turn) {
        const row = toStored(it)
        if (row) await guard(api.saveMessage(sid, row[0], row[1]))
      }
      sessions.value = await api.listSessions()
      await refreshChanges()
    }
    const next = followUp[sid]; delete followUp[sid]
    if (next) await sendTo(s, next)
  }
  const followUp: Record<string, string> = {}
  /** A note for the agent: sent now, or once the running turn ends. */
  async function sendNote(sid: string, text: string) {
    const s = sessions.value.find(x => x.id === sid); if (!s) return
    if (running[sid]) followUp[sid] = text
    else await sendTo(s, text)
  }
  async function cancel() {
    const sid = view.value === 'team' ? team.value?.members[teamTarget.value]?.sessionId : currentId.value
    if (sid) await api.cancel(sid)
  }

  // ----- teams: one session (and one agent process) per member -----
  const saveTeams = () => keep('psi.teams', teams.value)
  async function openTeam(id: string) {
    teamId.value = id; view.value = 'team'; teamTarget.value = 0; useNav().go('pencil')
    const t = team.value; if (!t || !primary.value) return
    waking.value = true
    for (const m of t.members) {
      if (m.sessionId && sessions.value.some(s => s.id === m.sessionId)) { if (!items[m.sessionId]) await loadItems(m.sessionId); continue }
      const s = await guard(api.createSession(`${t.name} · ${agentName(m.agentId)}`, m.agentId))
      if (s) { m.sessionId = s.id; items[s.id] = [] }
    }
    sessions.value = await api.listSessions(); saveTeams()
    waking.value = false
  }
  async function loadItems(id: string) {
    const msgs = (await api.sessionMessages(id)) ?? []
    items[id] = msgs.map(([role, body]) => fromStored(role, body)).filter((it): it is Item => it !== null)
  }
  function createTeam(name: string) {
    const t: Team = { id: 't' + Date.now(), name, members: [{ agentId: agentId.value, role: 'leader' }] }
    teams.value.push(t); saveTeams(); void openTeam(t.id)
  }
  async function addMember(agent: string) {
    const t = team.value; if (!t || t.members.some(m => m.agentId === agent)) return
    t.members.push({ agentId: agent, role: 'member' }); saveTeams(); await openTeam(t.id)
  }
  function removeMember(agent: string) {
    const t = team.value; if (!t) return
    t.members = t.members.filter(m => m.agentId !== agent || m.role === 'leader'); teamTarget.value = 0; saveTeams()
  }
  /** v1: the message goes to the chosen member (the leader by default). Leader delegation is phase 8. */
  async function sendTeam(text: string) {
    const m = team.value?.members[teamTarget.value]; if (!m?.sessionId) return
    const s = sessions.value.find(x => x.id === m.sessionId); if (s) await sendTo(s, text.trim())
  }

  function onEvent(sid: string, e: AcpEvent) {
    const list = (items[sid] ??= [])
    applyEvent(list, e, {
      lastText: [...list].reverse().find(i => i.t === 'user')?.text,
      fileWritten: p => { void reloadFile(p); void refreshChanges() },
      fileStaged: f => useStaged().onStaged(sid, f),
      writtenOutside: () => { void useStaged().refresh(sid); void refreshChanges() },
      selfApproves: () => {
        const agent = sessions.value.find(s => s.id === sid)?.agent ?? '', key = 'psi.warned.' + agent
        if (localStorage.getItem(key)) return
        localStorage.setItem(key, '1')
        list.push({ t: 'note', level: 'warn', text: `${agentName(agent)} approves its own edits: it wrote without asking. psi staged the write all the same: nothing reaches disk until you approve it.` })
      },
    })
  }
  /** Request changes refuses the edit; the note goes to the agent once the turn ends. */
  async function answer(item: Extract<Item, { t: 'perm' }>, decision: Decision | null, label: string, note = '') {
    item.answer = label
    const sid = Object.keys(items).find(k => items[k].includes(item))
    if (decision === 'requestChanges' && note.trim() && sid) followUp[sid] = note.trim()
    await api.answerPermission(item.requestId, decision)
  }

  /** Own sign-in: the agent runs its login (often in the browser), then the message goes again. */
  async function signIn(item: Extract<Item, { t: 'signin' }>, methodId: string) {
    const sid = Object.keys(items).find(k => items[k].includes(item)); const s = sessions.value.find(x => x.id === sid)
    if (!sid || !s) return
    item.done = 'Signing in…'
    try { await api.signIn(sid, methodId) } catch (e) { item.done = undefined; error.value = String(e); return }
    item.done = 'Signed in'
    if (item.text) await sendTo(s, item.text, true)
  }

  return {
    ready, real, roots, included, primary, rootOf, shortPath, tree, changes, sessions, agents, items, running, currentId, view, right, showSide, showRight, agentId, perm,
    tabs, activeTab, texts, error, current, timeline, agentName,
    init, addFolder, removeFolder, updateFolder, draftAppend, openWith, renamePath, deletePath, openIn, addToChat, teams, team, teamId, teamTarget, teamLayout, waking, openTeam, createTeam, addMember, removeMember, sendTeam, refreshChanges, track, openFile, closeTab, edit, save, revert, fileDiff, setRight, newSession, openSession,
    setPerm, setAgent, markDone, send, sendNote, afterSave, cancel, answer, signIn,
  }
})
