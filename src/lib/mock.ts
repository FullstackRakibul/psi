// Browser-only stand-in for the Rust core. Same events, same shapes, same path
// rules (outside, excluded, read-only, .env), no files touched. Lets you run
// `npm run dev` and design the UI before wiring a real agent.

import type { Backend } from './api'
import type { AcpEvent, Decision, Entry, FileChange, PermMode, RootView, Session } from './types'
import { lineDiff, stats } from './diff'
import { gitMethods, makeGit } from './mock-git'
import { agentMethods } from './mock-agents'

const R1 = 'D:/alpha/kotha', R2 = 'E:/work/kotha-api'
const L = (a: string[]) => a.join('\n')
const FRONT: Record<string, string | null> = {
  'AGENTS.md': L(['---', 'title: kotha agent canon', '---', '', '# Rules {#rules}', '', '- React + Vite + Tailwind. Use theme tokens, not raw grays.', '- Ask before writing. Every change must show as a diff.', '- Never read `.env*` files.', '']),
  'CLAUDE.md': '@AGENTS.md\n',
  'README.md': '# kotha\n\nCompany site built with React, Vite and Tailwind.\n',
  'package.json': L(['{', '  "name": "kotha",', '  "private": true,', '  "scripts": { "dev": "vite", "build": "vite build" }', '}', '']),
  'tailwind.config.js': "export default { content: ['./index.html', './src/**/*.{js,jsx}'] }\n",
  'vite.config.js': "import { defineConfig } from 'vite'\nimport react from '@vitejs/plugin-react'\n\nexport default defineConfig({ plugins: [react()] })\n",
  'index.html': '<!doctype html>\n<div id="root"></div>\n<script type="module" src="/src/main.jsx"></script>\n',
  'src/main.jsx': "import { createRoot } from 'react-dom/client'\nimport App from './App'\n\ncreateRoot(document.getElementById('root')).render(<App />)\n",
  'src/App.jsx': "import Contact from './pages/Contact'\n\nexport default function App() {\n  return <Contact />\n}\n",
  'src/pages/Contact.jsx': L([
    'const leaders = [',
    "  { name: 'Leader One', role: 'Chairman' },",
    "  { name: 'Leader Two', role: 'Managing Director' },",
    ']',
    '',
    'export default function Contact() {',
    '  return (',
    '    <section className="p-8">',
    '      <h1 className="text-2xl text-gray-900">Contact</h1>',
    '      <ul>',
    '        {leaders.map(l => <li key={l.name}>{l.name} - {l.role}</li>)}',
    '      </ul>',
    '    </section>',
    '  )',
    '}',
    '',
  ]),
  '.env.Production': null,
}
const BACK: Record<string, string | null> = {
  'Program.cs': 'var builder = WebApplication.CreateBuilder(args);\nbuilder.Services.AddControllers();\nvar app = builder.Build();\napp.MapControllers();\napp.Run();\n',
  'Controllers/LeadersController.cs': 'using Microsoft.AspNetCore.Mvc;\n\n[ApiController, Route("api/leaders")]\npublic class LeadersController : ControllerBase\n{\n    [HttpGet] public string[] Get() => ["Leader One", "Leader Two"];\n}\n',
  'appsettings.json': '{\n  "Logging": { "LogLevel": { "Default": "Information" } }\n}\n',
  '.env': null,
}
const at = (root: string, m: Record<string, string | null>) => Object.entries(m).map(([k, v]) => [root + '/' + k, v] as const)
const BASE: Record<string, string | null> = Object.fromEntries([...at(R1, FRONT), ...at(R2, BACK)])
const files: Record<string, string | null> = { ...BASE }
const CONTACT = R1 + '/src/pages/Contact.jsx'
const NEW_CONTACT = L([
  'const leaders = [',
  "  { name: 'Leader One', role: 'Chairman' },",
  "  { name: 'Leader Two', role: 'Managing Director' },",
  "  { name: 'Leader Three', role: 'Director, Operations' },",
  ']',
  '',
  'export default function Contact() {',
  '  return (',
  '    <section className="p-8">',
  '      <h1 className="text-2xl font-semibold text-ink">Leadership</h1>',
  '      <ul className="mt-4 grid gap-3 sm:grid-cols-2">',
  '        {leaders.map(l => (',
  '          <li key={l.name} className="rounded-lg border border-line p-4">',
  '            <p className="font-medium text-ink">{l.name}</p>',
  '            <p className="text-sm text-muted">{l.role}</p>',
  '          </li>',
  '        ))}',
  '      </ul>',
  '    </section>',
  '  )',
  '}',
  '',
])

let roots: RootView[] = [
  { id: 'r1', path: R1, label: 'kotha', role: 'Frontend', included: true, readOnly: false, tracked: true },
  { id: 'r2', path: R2, label: 'kotha-api', role: 'Backend', included: true, readOnly: false, tracked: true },
]
const rootOf = (p: string) => roots.find(r => p === r.path || p.startsWith(r.path + '/'))
const rel = (p: string) => { const r = rootOf(p); return r ? p.slice(r.path.length + 1) : p }
/** The same refusals as MultiRoot::guard / guard_write in psi-core. */
function locate(p: string, write = false): RootView {
  const r = rootOf(p)
  if (!r) throw new Error(`${p} is outside the included folders`)
  if (!r.included) throw new Error(`the folder "${r.label}" is excluded from the context: ${p}`)
  for (const seg of rel(p).split('/')) {
    if (seg === '.git') throw new Error('the .git folder is off limits')
    if (seg === '.env' || seg.startsWith('.env.')) throw new Error(`.env files are never read or written: ${p}`)
  }
  if (write && r.readOnly) throw new Error(`the folder "${r.label}" is read-only: ${p}`)
  return r
}
const inRoot = (r: RootView) => Object.keys(files).filter(p => p.startsWith(r.path + '/'))

const day = 86400000
let sessions: Session[] = [
  { id: 'm1', project: 'hameemgroup', title: 'Update contact page leadership list', agent: 'claude', status: 'active', created: Date.now() - 32 * day, updated: Date.now() - 31 * day, added: 57, deleted: 9 },
  { id: 'm2', project: 'weavo-Go', title: 'This guide explains how to integrate the PO API', agent: 'pandulipi', status: 'active', created: Date.now() - 190 * day, updated: Date.now() - 185 * day, added: 0, deleted: 0 },
  { id: 'm3', project: 'weavo-Go', title: 'This guide explains how to integrate buyer sync', agent: 'gemini', status: 'done', created: Date.now() - 200 * day, updated: Date.now() - 186 * day, added: 12, deleted: 3 },
]
const messages: Record<string, [string, any][]> = {}
let policy: PermMode = 'ask'
const waiting = new Map<string, (d: Decision | null) => void>()
const chatApproved = new Set<string>()
const sleep = (ms: number) => new Promise(r => setTimeout(r, ms))
let keyPrefix: string | null = null
const git = makeGit(Object.keys(FRONT).filter(p => FRONT[p] !== null))

async function stream(emit: (e: AcpEvent) => void, sid: string, text: string) {
  for (const w of text.match(/\S+\s*/g) ?? []) {
    emit({ type: 'update', sessionId: sid, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: w } } })
    await sleep(22)
  }
}

export const mock: Backend = {
  real: false,
  pickFolder: async () => 'F:/docs/kotha-handbook',
  listRoots: async () => roots.map(r => ({ ...r })),
  addRoot: async (path, role) => {
    const p = path.replace(/\\/g, '/').replace(/\/$/, '')
    const clash = roots.find(r => p.startsWith(r.path + '/') || r.path.startsWith(p + '/') || r.path === p)
    if (clash) throw new Error(`${p} overlaps "${clash.label}" (${clash.path}), which is already in the context`)
    const n = Math.max(0, ...roots.map(r => Number(r.id.slice(1)) || 0)) + 1
    roots.push({ id: 'r' + n, path: p, label: p.split('/').pop() || p, role: role ?? '', included: true, readOnly: false, tracked: false })
    files[p + '/README.md'] = '# Handbook\n\nHow the kotha team works.\n'
    return mock.listRoots()
  },
  removeRoot: async id => { roots = roots.filter(r => r.id !== id); return mock.listRoots() },
  updateRoot: async (id, patch) => { roots = roots.map(r => (r.id === id ? { ...r, ...patch } : r)); return mock.listRoots() },
  tree: async () => {
    const out: Entry[] = []
    for (const r of roots.filter(r => r.included)) {
      const dirs = new Set<string>()
      const own = inRoot(r).map(rel)
      for (const p of own) p.split('/').slice(0, -1).forEach((_, i, a) => dirs.add(a.slice(0, i + 1).join('/')))
      for (const d of dirs) out.push({ root: r.id, path: r.path + '/' + d, rel: d, isDir: true, locked: false })
      for (const p of own) out.push({ root: r.id, path: r.path + '/' + p, rel: p, isDir: false, locked: files[r.path + '/' + p] === null })
    }
    return out.sort((a, b) => a.root.localeCompare(b.root) || a.rel.localeCompare(b.rel))
  },
  readFile: async p => { locate(p); return files[p] ?? '' },
  saveFile: async (p, c) => { locate(p, true); files[p] = c },
  renamePath: async (from, to) => {
    if (locate(from, true) !== locate(to, true)) throw new Error('moving between folders is not supported; copy the file instead')
    for (const p of Object.keys(files)) if (p === from || p.startsWith(from + '/')) { files[to + p.slice(from.length)] = files[p]; delete files[p] }
  },
  deletePath: async p => { locate(p, true); for (const k of Object.keys(files)) if (k === p || k.startsWith(p + '/')) delete files[k] },
  openIn: async target => { throw new Error(`"Open in ${target}" works in the desktop app, not in the browser mock.`) },
  trackChanges: async root => { const r = roots.find(x => x.id === root); if (!r) return; r.tracked = true; for (const p of inRoot(r)) BASE[p] = files[p] },
  changes: async () => roots.filter(r => r.included && r.tracked).flatMap(r => inRoot(r)
    .filter(p => files[p] !== null && files[p] !== BASE[p])
    .map((p): FileChange => ({ path: rel(p), root: r.id, abs: p, status: BASE[p] === undefined ? 'A' : 'M', ...stats(lineDiff(BASE[p] ?? '', files[p]!)) }))),
  fileDiff: async p => { locate(p); return lineDiff(BASE[p] ?? '', files[p] ?? '') },
  revertFile: async p => { locate(p, true); if (BASE[p] === undefined) delete files[p]; else files[p] = BASE[p] },
  ...gitMethods(git, root => root === 'r1', path => FRONT[path]),
  gitStatus: async root => {
    if (root !== 'r1') throw new Error('this folder is not a git repository')
    return { staged: [], unstaged: (await mock.changes()).filter(c => c.root === root).map(c => ({ ...c, root: '', abs: '', status: c.status === 'A' ? '?' as const : c.status })), conflicted: [] }
  },
  ...agentMethods(),
  listSessions: async () => [...sessions].sort((a, b) => b.updated - a.updated),
  createSession: async (title, agent) => { const s: Session = { id: 's' + Date.now(), project: roots.find(r => r.included)?.label ?? 'kotha', title, agent, status: 'active', created: Date.now(), updated: Date.now(), added: 0, deleted: 0 }; sessions.push(s); return s },
  updateSession: async (id, title, status) => { sessions = sessions.map(s => s.id === id ? { ...s, title: title ?? s.title, status: (status as Session['status']) ?? s.status, updated: Date.now() } : s) },
  sessionMessages: async id => messages[id] ?? [],
  saveMessage: async (id, role, body) => { (messages[id] ??= []).push([role, body]) },
  setPolicy: async m => { policy = m },
  answerPermission: async (id, d) => { const f = waiting.get(id); waiting.delete(id); f?.(d); return !!f },
  cancel: async () => {},
  oddityStatus: async () => ({ keyPrefix }),
  setOddityKey: async k => { if (k && !k.startsWith('odd_')) throw new Error('only odd_… gateway keys are stored here'); keyPrefix = k ? k.slice(0, 8) + '…' : null },
  oddityModels: async () => ['claude-opus', 'gemini-pro', 'deepseek-chat', 'llama-4-maverick:free', 'gemma4:12b'],

  async prompt(sid, _agent, text, emit) {
    const tool = (id: string, title: string, status: string, kind = 'read') => emit({ type: 'update', sessionId: sid, update: { sessionUpdate: id.endsWith('+') ? 'tool_call_update' : 'tool_call', toolCallId: id.replace('+', ''), title, kind, status } })
    emit({ type: 'update', sessionId: sid, update: { sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Read the canon first, then the page.' } } })
    await sleep(300)
    for (const p of [R1 + '/AGENTS.md', CONTACT, R2 + '/Controllers/LeadersController.cs']) {
      try { locate(p); tool('r-' + p, `Read ${rel(p)}`, 'completed'); emit({ type: 'fileRead', path: p }) } catch (e) { tool('r-' + p, `Read ${rel(p)}`, 'failed'); emit({ type: 'refused', path: p, reason: String(e).replace(/^Error: /, '') }) }
      await sleep(250)
    }
    if (/explain|what|how/i.test(text)) { await stream(emit, sid, 'kotha is a React + Vite site. `src/App.jsx` renders the Contact page, which maps a `leaders` array into a list. AGENTS.md asks for theme tokens and diffs before every write.'); return 'end_turn' }
    await stream(emit, sid, 'I will add the third leader and turn the list into cards that use the theme tokens. ')
    tool('e1', 'Edit src/pages/Contact.jsx', 'pending', 'edit')
    let allowed = policy === 'auto'
    if (policy === 'read') allowed = false
    else if (policy === 'ask' && chatApproved.has(sid)) allowed = true
    else if (policy === 'ask') {
      const requestId = 'perm-' + Date.now()
      const d = await new Promise<Decision | null>(res => {
        waiting.set(requestId, res)
        emit({ type: 'permission', requestId, params: { sessionId: sid, toolCall: { toolCallId: 'e1', title: 'Edit src/pages/Contact.jsx', kind: 'edit', content: [{ type: 'diff', path: CONTACT, oldText: files[CONTACT], newText: NEW_CONTACT }] }, options: [{ optionId: 'allow', name: 'Allow once', kind: 'allow_once' }, { optionId: 'always', name: 'Allow for this session', kind: 'allow_always' }, { optionId: 'reject', name: 'Deny', kind: 'reject_once' }] } })
      })
      if (d === 'approveChat') chatApproved.add(sid)
      allowed = d === 'approve' || d === 'approveChat'
    }
    if (!allowed) { tool('e1+', 'Edit src/pages/Contact.jsx', 'failed', 'edit'); if (policy === 'read') emit({ type: 'refused', path: CONTACT, reason: 'read-only mode: writes are refused' }); await stream(emit, sid, 'No files changed.'); return 'end_turn' }
    try { await mock.saveFile(CONTACT, NEW_CONTACT) } catch (e) { tool('e1+', 'Edit src/pages/Contact.jsx', 'failed', 'edit'); emit({ type: 'refused', path: CONTACT, reason: String(e).replace(/^Error: /, '') }); return 'end_turn' }
    emit({ type: 'fileWritten', path: CONTACT })
    tool('e1+', 'Edit src/pages/Contact.jsx', 'completed', 'edit')
    tool('b1', 'Run npm run build', 'in_progress', 'execute'); await sleep(900); tool('b1+', 'Run npm run build · ✓ built in 2.1s', 'completed', 'execute')
    await stream(emit, sid, 'Done: three leaders, shown as token-styled cards. Open **Changes** to review or revert.')
    sessions = sessions.map(s => s.id === sid ? { ...s, added: 14, deleted: 4, updated: Date.now() } : s)
    return 'end_turn'
  },
}
