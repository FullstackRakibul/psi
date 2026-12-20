// Browser-only stand-in for the Rust core. Same events, same shapes, no files touched.
// Lets you run `npm run dev` and design the UI before wiring a real agent.

import type { Backend } from './api'
import type { AcpEvent, CommitInfo, FileChange, PermMode, Session } from './types'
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

// ----- Git view: a generated history with branches, merges and agent authors -----
// Seeded, so every reload draws the same graph. Add ?commits=10000 to the dev
// URL to check scrolling a large history.

interface MockCommit extends CommitInfo { message: string; files: string[] }
const git = (() => {
  let seed = 7
  const rnd = () => { seed |= 0; seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296 }
  const pick = <T>(a: readonly T[]) => a[Math.floor(rnd() * a.length)]
  const hex = () => Array.from({ length: 40 }, () => '0123456789abcdef'[Math.floor(rnd() * 16)]).join('')
  const people = [
    { author: 'KAKAROT', email: 'kakarot@kotha.dev', agent: false },
    { author: 'Rina Das', email: 'rina@kotha.dev', agent: false },
    { author: 'Claude', email: 'noreply@anthropic.com', agent: true },
    { author: 'pandulipi', email: 'pandulipi@oddity.lan', agent: true },
    { author: 'Gemini CLI', email: 'gemini@oddity.lan', agent: true },
  ]
  const verbs = ['Add', 'Fix', 'Tidy', 'Update', 'Split', 'Rename', 'Document', 'Test']
  const things = ['contact page cards', 'leadership list', 'theme tokens', 'build script', 'header layout', 'footer links', 'route table', 'image sizes', 'form validation', 'README setup steps']
  const paths = Object.keys(BASE).filter(p => BASE[p] !== null)
  const n = Math.max(10, Math.min(20000, Number(new URLSearchParams(globalThis.location?.search ?? '').get('commits')) || 420))
  const commits = new Map<string, MockCommit>()
  const created: string[] = []
  const t0 = Math.floor(Date.now() / 1000) - n * 5400
  const make = (parents: string[], message: string, who = pick(people)): string => {
    const id = hex()
    const files = [...new Set([pick(paths), pick(paths)])].slice(0, 1 + Math.floor(rnd() * 2))
    commits.set(id, { id, short: id.slice(0, 7), parents, ...who, time: t0 + created.length * 5400, summary: message.split('\n')[0], message, files })
    created.push(id)
    return id
  }
  let main = make([], 'Initial commit', people[0])
  const firstParents: string[] = [main]
  const active: { name: string; tip: string; own: number }[] = []
  const names = ['feature/leadership-cards', 'fix/footer-links', 'agent/theme-tokens', 'feature/contact-form', 'chore/build', 'agent/route-table']
  let nameNo = 0
  const tags: Record<string, string> = {}
  while (created.length < n) {
    const r = rnd()
    if (active.length < 3 && r < 0.1) active.push({ name: names[nameNo++ % names.length] + (nameNo > names.length ? '-' + nameNo : ''), tip: main, own: 0 })
    else if (active.length && r < 0.42) { const b = pick(active); b.tip = make([b.tip], `${pick(verbs)} ${pick(things)}`); b.own++ }
    else if (active.length && r < 0.5 && active[0].own > 0) {
      const b = active.shift()!
      main = make([main, b.tip], `Merge branch '${b.name}'`, people[0]); firstParents.push(main)
    } else {
      const who = pick(people)
      main = make([main], `${pick(verbs)} ${pick(things)}` + (who.agent && who.author === 'Claude' ? '' : rnd() < 0.15 ? '\n\nCo-Authored-By: Claude <noreply@anthropic.com>' : ''), who)
      firstParents.push(main)
      if (firstParents.length % 60 === 0) tags[`v0.${firstParents.length / 60}.0`] = main
    }
  }
  for (const c of commits.values()) c.agent ||= /co-authored-by:.*(claude|gemini|pandulipi|noreply@anthropic\.com)/i.test(c.message)
  const branches: Record<string, string> = { main }
  for (const b of active) branches[b.name] = b.tip
  const remotes: Record<string, string> = { 'origin/main': firstParents[Math.max(0, firstParents.length - 3)] }
  if (active[0]) remotes['origin/' + active[0].name] = active[0].tip
  const stash = make([main], 'WIP on main: tweak header spacing', people[0])
  created.pop() // a stash is not part of history
  return { commits, order: created.reverse(), branches, remotes, tags, head: 'main', stashes: [{ index: 0, message: 'WIP on main: tweak header spacing', id: stash }] }
})()

function reach(from: string[]): Set<string> {
  const seen = new Set<string>(), todo = [...from]
  while (todo.length) { const id = todo.pop()!; if (seen.has(id)) continue; seen.add(id); todo.push(...(git.commits.get(id)?.parents ?? [])) }
  return seen
}
const info = ({ message: _m, files: _f, ...c }: MockCommit): CommitInfo => c
function commitFiles(c: MockCommit): FileChange[] {
  return c.files.map((path, i) => ({ path, status: 'M', added: 1 + ((c.id.charCodeAt(i) + i) % 9), deleted: (c.id.charCodeAt(i + 3) % 5) }))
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
  gitLog: async (all, skip) => {
    let order = git.order
    if (!all) { const r = reach([git.branches[git.head]]); order = order.filter(id => r.has(id)) }
    return { commits: order.slice(skip, skip + 300).map(id => info(git.commits.get(id)!)), more: skip + 300 < order.length }
  },
  gitRefs: async () => {
    const ab = (a: string, b: string) => { const ra = reach([a]), rb = reach([b]); return [[...ra].filter(x => !rb.has(x)).length, [...rb].filter(x => !ra.has(x)).length] }
    const local = Object.entries(git.branches).map(([name, id]) => {
      const upstream = git.remotes['origin/' + name] ? 'origin/' + name : null
      const [ahead, behind] = upstream ? ab(id, git.remotes[upstream]) : [0, 0]
      return { name, id, current: name === git.head, remote: false, upstream, ahead, behind }
    }).sort((a, b) => Number(b.current) - Number(a.current) || a.name.localeCompare(b.name))
    const remote = Object.entries(git.remotes).map(([name, id]) => ({ name, id, current: false, remote: true, upstream: null, ahead: 0, behind: 0 }))
    return {
      head: git.head, headId: git.branches[git.head], detached: false, branches: [...local, ...remote],
      tags: Object.entries(git.tags).map(([name, id]) => ({ name, id })), stashes: git.stashes, state: 'clean',
    }
  },
  gitStatus: async () => ({ staged: [], unstaged: (await mock.changes()).map(c => ({ ...c, status: c.status === 'A' ? '?' : c.status })), conflicted: [] }),
  gitCommitDetail: async id => {
    const c = git.commits.get(id); if (!c) throw new Error('no such commit ' + id)
    return { commit: info(c), message: c.message, committer: c.author, commitTime: c.time, files: commitFiles(c) }
  },
  gitCommitDiff: async (id, path) => {
    const c = git.commits.get(id); if (!c) throw new Error('no such commit ' + id)
    if (files[path] === null) throw new Error('.env files are never shown in a diff')
    const before = (BASE[path] ?? '').split('\n')
    const after = [...before]; after.splice(Math.min(2, after.length), 1, `// ${c.summary}`)
    return lineDiff(before.join('\n'), after.join('\n'))
  },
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
