// Browser-only stand-in for the Rust core. Same events, same shapes, no files touched.
// Lets you run `npm run dev` and design the UI before wiring a real agent.

import type { Backend } from './api'
import type { AcpEvent, PermMode, Session } from './types'
import { lineDiff, stats } from './diff'

const L = (a: string[]) => a.join('\n')
const BASE: Record<string, string | null> = {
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
const files: Record<string, string | null> = { ...BASE }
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

const day = 86400000
let sessions: Session[] = [
  { id: 'm1', project: 'hameemgroup', title: 'Update contact page leadership list', agent: 'claude', status: 'active', created: Date.now() - 32 * day, updated: Date.now() - 31 * day, added: 57, deleted: 9 },
  { id: 'm2', project: 'weavo-Go', title: 'This guide explains how to integrate the PO API', agent: 'pandulipi', status: 'active', created: Date.now() - 190 * day, updated: Date.now() - 185 * day, added: 0, deleted: 0 },
  { id: 'm3', project: 'weavo-Go', title: 'This guide explains how to integrate buyer sync', agent: 'gemini', status: 'done', created: Date.now() - 200 * day, updated: Date.now() - 186 * day, added: 12, deleted: 3 },
]
const messages: Record<string, [string, any][]> = {}
let tracked = true
let policy: PermMode = 'ask'
let wsName = 'kotha'
const waiting = new Map<string, (opt: string | null) => void>()
const sleep = (ms: number) => new Promise(r => setTimeout(r, ms))
let keyPrefix: string | null = null

async function stream(emit: (e: AcpEvent) => void, sid: string, text: string) {
  for (const w of text.match(/\S+\s*/g) ?? []) {
    emit({ type: 'update', sessionId: sid, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: w } } })
    await sleep(22)
  }
}

export const mock: Backend = {
  real: false,
  pickFolder: async () => 'D:/alpha/kotha',
  openWorkspace: async path => { wsName = path.split(/[\\/]/).pop() || 'kotha'; return { name: wsName, root: path, tracked, tree: await mock.tree() } },
  tree: async () => {
    const dirs = new Set<string>()
    for (const p of Object.keys(files)) p.split('/').slice(0, -1).forEach((_, i, a) => dirs.add(a.slice(0, i + 1).join('/')))
    return [...[...dirs].map(path => ({ path, isDir: true, locked: false })), ...Object.keys(files).map(path => ({ path, isDir: false, locked: files[path] === null }))].sort((a, b) => a.path.localeCompare(b.path))
  },
  readFile: async p => { if (files[p] == null) throw new Error('.env files are never read or written'); return files[p]! },
  saveFile: async (p, c) => { files[p] = c },
  renamePath: async (from, to) => {
    if (files[from] === null) throw new Error('.env files are never read or written')
    for (const p of Object.keys(files)) if (p === from || p.startsWith(from + '/')) { files[to + p.slice(from.length)] = files[p]; delete files[p] }
  },
  deletePath: async p => { if (files[p] === null) throw new Error('.env files are never read or written'); for (const k of Object.keys(files)) if (k === p || k.startsWith(p + '/')) delete files[k] },
  openIn: async target => { throw new Error(`"Open in ${target}" works in the desktop app, not in the browser mock.`) },
  trackChanges: async () => { tracked = true; Object.assign(BASE, files) },
  changes: async () => tracked ? Object.keys(files).filter(p => files[p] !== null && files[p] !== BASE[p]).map(p => ({ path: p, status: BASE[p] === undefined ? 'A' : 'M', ...stats(lineDiff(BASE[p] ?? '', files[p]!)) })) : [],
  fileDiff: async p => lineDiff(BASE[p] ?? '', files[p] ?? ''),
  revertFile: async p => { if (BASE[p] === undefined) delete files[p]; else files[p] = BASE[p] },
  listAgents: async () => [
    { id: 'pandulipi', name: 'pandulipi', command: 'agent', args: ['acp'] },
    { id: 'claude', name: 'Claude Code', command: 'npx', args: ['-y', '@zed-industries/claude-code-acp'] },
    { id: 'gemini', name: 'Gemini CLI', command: 'gemini', args: ['--experimental-acp'] },
  ],
  listSessions: async () => [...sessions].sort((a, b) => b.updated - a.updated),
  createSession: async (title, agent) => { const s: Session = { id: 's' + Date.now(), project: wsName, title, agent, status: 'active', created: Date.now(), updated: Date.now(), added: 0, deleted: 0 }; sessions.push(s); return s },
  updateSession: async (id, title, status) => { sessions = sessions.map(s => s.id === id ? { ...s, title: title ?? s.title, status: (status as Session['status']) ?? s.status, updated: Date.now() } : s) },
  sessionMessages: async id => messages[id] ?? [],
  saveMessage: async (id, role, body) => { (messages[id] ??= []).push([role, body]) },
  setPolicy: async m => { policy = m },
  answerPermission: async (id, opt) => { const f = waiting.get(id); waiting.delete(id); f?.(opt); return !!f },
  cancel: async () => {},
  oddityStatus: async () => ({ keyPrefix }),
  setOddityKey: async k => { if (k && !k.startsWith('odd_')) throw new Error('only odd_… gateway keys are stored here'); keyPrefix = k ? k.slice(0, 8) + '…' : null },
  oddityModels: async () => ['claude-opus', 'gemini-pro', 'deepseek-chat', 'llama-4-maverick:free', 'gemma4:12b'],

  async prompt(sid, _agent, text, emit) {
    const tool = (id: string, title: string, status: string, kind = 'read') => emit({ type: 'update', sessionId: sid, update: { sessionUpdate: id.endsWith('+') ? 'tool_call_update' : 'tool_call', toolCallId: id.replace('+', ''), title, kind, status } })
    emit({ type: 'update', sessionId: sid, update: { sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Read the canon first, then the page.' } } })
    await sleep(300)
    for (const p of ['AGENTS.md', 'src/pages/Contact.jsx']) { tool('r-' + p, `Read ${p}`, 'completed'); emit({ type: 'fileRead', path: p }); await sleep(250) }
    if (/explain|what|how/i.test(text)) { await stream(emit, sid, 'kotha is a React + Vite site. `src/App.jsx` renders the Contact page, which maps a `leaders` array into a list. AGENTS.md asks for theme tokens and diffs before every write.'); return 'end_turn' }
    await stream(emit, sid, 'I will add the third leader and turn the list into cards that use the theme tokens. ')
    tool('e1', 'Edit src/pages/Contact.jsx', 'pending', 'edit')
    let allowed = policy === 'auto'
    if (policy === 'read') allowed = false
    else if (policy === 'ask') {
      const requestId = 'perm-' + Date.now()
      const opt = await new Promise<string | null>(res => {
        waiting.set(requestId, res)
        emit({ type: 'permission', requestId, params: { sessionId: sid, toolCall: { toolCallId: 'e1', title: 'Edit src/pages/Contact.jsx', kind: 'edit', content: [{ type: 'diff', path: 'src/pages/Contact.jsx', oldText: files['src/pages/Contact.jsx'], newText: NEW_CONTACT }] }, options: [{ optionId: 'allow', name: 'Allow once', kind: 'allow_once' }, { optionId: 'always', name: 'Allow for this session', kind: 'allow_always' }, { optionId: 'reject', name: 'Deny', kind: 'reject_once' }] } })
      })
      allowed = opt === 'allow' || opt === 'always'
    }
    if (!allowed) { tool('e1+', 'Edit src/pages/Contact.jsx', 'failed', 'edit'); if (policy === 'read') emit({ type: 'refused', path: 'src/pages/Contact.jsx', reason: 'read-only mode: writes are refused' }); await stream(emit, sid, 'No files changed.'); return 'end_turn' }
    files['src/pages/Contact.jsx'] = NEW_CONTACT
    emit({ type: 'fileWritten', path: 'src/pages/Contact.jsx' })
    tool('e1+', 'Edit src/pages/Contact.jsx', 'completed', 'edit')
    tool('b1', 'Run npm run build', 'in_progress', 'execute'); await sleep(900); tool('b1+', 'Run npm run build · ✓ built in 2.1s', 'completed', 'execute')
    await stream(emit, sid, 'Done: three leaders, shown as token-styled cards. Open **Changes** to review or revert.')
    sessions = sessions.map(s => s.id === sid ? { ...s, added: 14, deleted: 4, updated: Date.now() } : s)
    return 'end_turn'
  },
}
