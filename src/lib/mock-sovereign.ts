// Browser stand-in for the Sovereign view: the same roles, models, reasons and
// starter skills as psi-core (sovereign/route.rs, skills.rs), with its checks
// mirrored roughly. Sample data only; the desktop app asks Rust.

import type { AgentCard, ModelInfo, RoleInfo, Routing, Skill, SovereignView } from './types'

const ROLES: RoleInfo[] = [
  { id: 'architect', name: 'Architect', icon: 'compass', writes: false, process: 'Read brief + rules → write the plan and the file list. No writes.', skills: ['architecture', 'business-rules'] },
  { id: 'service', name: 'Service builder', icon: 'server', writes: true, process: 'Read backend sections → write → `dotnet build` → fix once if red.', skills: ['architecture', 'code-style', 'commands', 'business-rules'] },
  { id: 'ui', name: 'UI builder', icon: 'layout', writes: true, process: 'Read frontend sections → write → `npm run build` → screenshot.', skills: ['ui-kit', 'code-style', 'commands'] },
  { id: 'fix', name: 'Small fix', icon: 'wrench', writes: true, process: "One file, one change, then the folder's check command.", skills: ['code-style', 'commands'] },
  { id: 'review', name: 'Reviewer', icon: 'eye', writes: false, process: 'Read the diff only → check every business rule and style rule → pass or list problems.', skills: ['business-rules', 'code-style'] },
]
const MODELS: ModelInfo[] = [
  { id: 'reason', hint: 'strongest reasoning route (Claude / GPT class)', cost: 3 },
  { id: 'coder', hint: 'code model (DeepSeek / Qwen coder class)', cost: 2 },
  { id: 'fast', hint: 'cheap and quick (Gemini Flash / Llama class)', cost: 1 },
  { id: 'local', hint: 'Qwen on the Mac Mini through Ollama, free and private', cost: 0 },
]
const FIT: Record<string, string> = {
  'architect:reason': 'Planning across folders needs the strongest reasoning.',
  'review:fast': 'Reading one diff against the rules is a quick job.',
  'service:coder': 'The cheapest route that writes C# and Vue well.',
  'ui:coder': 'The cheapest route that writes C# and Vue well.',
  'fix:local': 'One file, one change: free and private on your own machine.',
  reason: 'The strongest route, and the most expensive.', coder: 'A code model at low cost; less careful at planning.',
  fast: 'Cheap and quick; may miss details in larger work.', local: 'Free and private, but slower and weaker than the others.',
}
const why = (r: string, m: string) => FIT[`${r}:${m}`] ?? FIT[m]

const STARTER: [string, string, string[], string[]][] = [
  ['architecture', 'Architecture', ['architect', 'service'], ['Minimal API endpoint groups mounted by extension methods (`MapBuyerEndpoints`).', 'Every query is scoped to the owner first.', 'Vue: views call services; no fetch inside components.']],
  ['business-rules', 'Business rules', ['architect', 'service', 'review'], ['Buyer code: 3–6 capital letters, unique per owner.', 'A PO belongs to exactly one buyer.', 'Deleting a buyer with POs is refused, never cascaded.']],
  ['code-style', 'Code style', ['service', 'ui', 'fix', 'review'], ['C#: records for DTOs, `async` all the way, no `var` for numbers.', 'Vue 3 `<script setup>`, Tailwind classes, shadcn-style ui kit.', 'Names in plain English; files under 300 lines.']],
  ['commands', 'Commands', ['service', 'ui', 'fix'], ['backend: dotnet build', 'backend: dotnet run', 'frontend: npm run build', 'frontend: npm run dev', 'Never run migrations or `git` commands.']],
  ['ui-kit', 'UI kit', ['ui'], ['Use `src/components/ui/*` (Card, Button, Input, Badge).', 'Empty states with an icon and one action.', 'Every list has search and a loading state.']],
]

export function sovereignMethods(home: () => string | null, agents: () => Promise<AgentCard[]>) {
  const routing: Routing = { budget: 8000, plan: 'always', roles: { architect: { agent: 'sovereign', model: 'reason' }, service: { agent: 'pandulipi', model: 'coder' }, ui: { agent: 'opencode', model: 'coder' }, fix: { agent: 'goose', model: 'local' }, review: { agent: 'sovereign', model: 'fast' } }, skillsOff: [] }
  let made = new URLSearchParams(location.search).get('skills') !== 'none'
  const problem = (role: string, cards: AgentCard[]) => {
    const r = ROLES.find(x => x.id === role)!, a = cards.find(c => c.id === routing.roles[role].agent)
    if (!r.writes) return null
    if (!a) return `${r.name}: unknown agent "${routing.roles[role].agent}"`
    if (!a.installed) return `${r.name}: ${a.name} is not installed; install it in Agents first`
    if (a.terminal) return `${r.name}: ${a.name} runs in a terminal, where writes cannot be staged for review; pick an ACP agent`
    return null
  }
  async function view(): Promise<SovereignView> {
    const cards = await agents(), h = home()
    const skills: Skill[] = !h || !made ? [] : STARTER.map(([id, name, roles, lines]) => ({ id, name, roles, lines, roots: [], file: `${h}/.psi/skills/${id}.md`, rel: `.psi/skills/${id}.md`, enabled: !routing.skillsOff?.includes(id), problem: null }))
    const problems = Object.fromEntries(ROLES.map(r => [r.id, problem(r.id, cards)]).filter(([, p]) => p)) as Record<string, string>
    return {
      routing: structuredClone(routing), roles: ROLES, models: MODELS, why: Object.fromEntries(ROLES.map(r => [r.id, Object.fromEntries(MODELS.map(m => [m.id, why(r.id, m.id)]))])),
      agents: cards.map(c => ({ id: c.id, name: c.name, acp: !c.terminal, installed: c.installed })), problems, skills, file: h ? `${h}/.psi/sovereign.json` : null,
    }
  }
  return {
    sovereignView: view,
    async setRoute(role: string, agent: string, model: string) {
      const before = routing.roles[role]; routing.roles[role] = { agent, model }
      const p = problem(role, await agents()); if (p) { routing.roles[role] = before; throw new Error(p) }
      return view()
    },
    async setBudget(budget: number) {
      if (budget < 1000 || budget > 64000) throw new Error(`the budget must be between 1,000 and 64,000 tokens per step, not ${budget}`)
      routing.budget = budget; return view()
    },
    async toggleSkill(id: string, on: boolean) { routing.skillsOff = (routing.skillsOff ?? []).filter(s => s !== id).concat(on ? [] : [id]); return view() },
    async createStarterSkills() { made = true; return view() },
  }
}
