// Generated git history for the browser mock: branches, merges, agent authors.
// Seeded, so every reload draws the same graph. Add ?commits=10000 to the dev
// URL to check scrolling a large history.

import type { CommitInfo, FileChange } from './types'
import { lineDiff } from './diff'

interface MockCommit extends CommitInfo { message: string; files: string[] }
export function makeGit(paths: string[]) {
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
}
type Git = ReturnType<typeof makeGit>

function reach(git: Git, from: string[]): Set<string> {
  const seen = new Set<string>(), todo = [...from]
  while (todo.length) { const id = todo.pop()!; if (seen.has(id)) continue; seen.add(id); todo.push(...(git.commits.get(id)?.parents ?? [])) }
  return seen
}
const info = ({ message: _m, files: _f, ...c }: MockCommit): CommitInfo => c
function commitFiles(c: MockCommit): FileChange[] {
  return c.files.map((path, i) => ({ path, root: '', abs: '', status: 'M', added: 1 + ((c.id.charCodeAt(i) + i) % 9), deleted: (c.id.charCodeAt(i + 3) % 5) }))
}


/** The Git view's Backend methods over one generated history. `before(rel)` is a file's text at HEAD. */
export function gitMethods(git: Git, isRepo: (root: string) => boolean, before: (rel: string) => string | null | undefined) {
  const need = (root: string) => { if (!isRepo(root)) throw new Error('this folder is not a git repository') }
  const commit = (id: string) => { const c = git.commits.get(id); if (!c) throw new Error('no such commit ' + id); return c }
  return {
    gitLog: async (root: string, all: boolean, skip: number) => {
      need(root)
      let order = git.order
      if (!all) { const r = reach(git, [git.branches[git.head]]); order = order.filter(id => r.has(id)) }
      return { commits: order.slice(skip, skip + 300).map(id => info(git.commits.get(id)!)), more: skip + 300 < order.length }
    },
    gitRefs: async (root: string) => {
      need(root)
      const ab = (a: string, b: string) => { const ra = reach(git, [a]), rb = reach(git, [b]); return [[...ra].filter(x => !rb.has(x)).length, [...rb].filter(x => !ra.has(x)).length] }
      const local = Object.entries(git.branches).map(([name, id]) => {
        const upstream = git.remotes['origin/' + name] ? 'origin/' + name : null
        const [ahead, behind] = upstream ? ab(id, git.remotes[upstream]) : [0, 0]
        return { name, id, current: name === git.head, remote: false, upstream, ahead, behind }
      }).sort((a, b) => Number(b.current) - Number(a.current) || a.name.localeCompare(b.name))
      const remote = Object.entries(git.remotes).map(([name, id]) => ({ name, id, current: false, remote: true, upstream: null, ahead: 0, behind: 0 }))
      return {
        head: git.head, headId: git.branches[git.head], detached: false, branches: [...local, ...remote],
        tags: Object.entries(git.tags).map(([name, id]) => ({ name, id })), stashes: git.stashes, state: 'clean' as const,
      }
    },
    gitCommitDetail: async (root: string, id: string) => {
      need(root)
      const c = commit(id)
      return { commit: info(c), message: c.message, committer: c.author, commitTime: c.time, files: commitFiles(c) }
    },
    gitCommitDiff: async (root: string, id: string, path: string) => {
      need(root)
      const c = commit(id)
      const text = before(path)
      if (text === null) throw new Error('.env files are never shown in a diff')
      const lines = (text ?? '').split('\n')
      const after = [...lines]; after.splice(Math.min(2, after.length), 1, `// ${c.summary}`)
      return lineDiff(lines.join('\n'), after.join('\n'))
    },
  }
}
