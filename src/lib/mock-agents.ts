// Browser stand-in for the Agents list: a few cards shaped like psi-core's
// catalogue, with Install and Uninstall that only flip flags.

import type { AgentCard, AgentList, Connection, Ready } from './types'

const base = { description: '', version: null, icon: null, website: null, installed: false, update: false, selfApproves: false, terminal: false, hint: null, launch: null }
const npx = (pkg: string, ...args: string[]) => ({ program: 'npx', args: ['-y', pkg, ...args], env: {} })

const cards: AgentCard[] = [
  { ...base, id: 'pandulipi', name: 'pandulipi', description: "Oddity's coding agent, through your odd_… key.", license: 'GPL-3.0', free: true, route: 'oddity', source: 'starter', install: 'manual', installed: true, launch: { program: 'agent', args: ['acp'], env: {} }, hint: 'Comes with the Oddity CLI.' },
  { ...base, id: 'opencode', name: 'OpenCode', description: 'The open source coding agent.', version: '1.17.11', license: 'MIT', free: true, route: 'own', source: 'registry', install: 'binary' },
  { ...base, id: 'goose', name: 'goose', description: 'A local, extensible, open source AI agent.', version: '1.30.0', license: 'Apache-2.0', free: true, route: 'oddity', source: 'registry', install: 'binary', installed: true, update: true, launch: { program: 'C:/…/goose.exe', args: ['acp'], env: {} } },
  { ...base, id: 'qwen-code', name: 'Qwen Code', description: "Alibaba's Qwen coding assistant.", version: '0.30.9', license: 'Apache-2.0', free: true, route: 'both', source: 'registry', install: 'npx' },
  { ...base, id: 'gemini', name: 'Gemini CLI', description: "Google's official CLI for Gemini.", version: '0.42.0', license: 'Apache-2.0', free: true, route: 'own', source: 'custom', install: 'manual', installed: true, launch: { program: 'gemini', args: ['--acp'], env: {} } },
  { ...base, id: 'github-copilot-cli', name: 'GitHub Copilot', description: "GitHub's coding agent; a Copilot plan, or your own model through BYOK.", version: '1.0.129', license: 'proprietary', free: false, route: 'both', source: 'registry', install: 'npx', selfApproves: true },
  { ...base, id: 'claude-acp', name: 'Claude Agent', description: 'ACP wrapper for the Claude Agent SDK.', version: '0.118.1', license: 'proprietary', free: false, route: 'own', source: 'registry', install: 'npx' },
  { ...base, id: 'fast-agent', name: 'fast-agent', description: 'Code and build agents with comprehensive multi-provider support.', version: '0.6.10', license: 'Apache-2.0', free: true, route: 'own', source: 'registry', install: 'uvx' },
  { ...base, id: 'cortex-code', name: 'Cortex Code', description: 'Snowflake Cortex coding agent.', version: '1.0.0', license: 'proprietary', free: false, route: 'own', source: 'registry', install: 'unavailable', hint: 'No checked build for this computer in the registry.' },
  { ...base, id: 'aider', name: 'aider', description: 'AI pair programming in your terminal.', license: 'Apache-2.0', free: true, route: 'oddity', source: 'starter', install: 'manual', terminal: true, launch: { program: 'aider', args: [], env: {} }, hint: 'Install it yourself: python -m pip install aider-install && aider-install' },
]

const list = (): AgentList => ({ cards: cards.map(c => ({ ...c })), notice: null })
const find = (id: string) => { const c = cards.find(x => x.id === id); if (!c) throw new Error(`unknown agent ${id}`); return c }
const wait = () => new Promise(r => setTimeout(r, 900))

const picks: Record<string, Connection> = {}
/** The same reasons as psi-core's agents::connect::plan, for the cards the mock knows. */
function ready(c: AgentCard, hasKey: boolean, model: string): Ready {
  const connection: Connection = c.route === 'oddity' ? 'oddity' : c.route === 'own' ? 'own' : picks[c.id] ?? (hasKey ? 'oddity' : 'own')
  const no = (reason: string): Ready => ({ ok: false, connection, reason })
  if (!c.launch) return no(c.hint ? `${c.name} is not installed. ${c.hint}` : `install ${c.name} from the Agents tab first`)
  if (c.id === 'aider') return no(`\`aider\` is not on this computer. ${c.hint}`)
  if (connection === 'oddity' && !hasKey) return no(`${c.name} connects through Oddity: add your odd_… key in Settings`)
  if (connection === 'oddity' && c.id !== 'pandulipi' && !model) return no('pick a default model in Settings → Oddity gateway; this agent needs one')
  return { ok: true, connection, reason: null }
}

export const agentMethods = (hasKey: () => boolean, model: () => string) => ({
  agentReady: async (id: string) => ready(find(id), hasKey(), model()),
  setConnection: async (id: string, c: Connection) => { picks[id] = c; return ready(find(id), hasKey(), model()) },
  listAgents: async (_refresh: boolean) => list(),
  installAgent: async (id: string) => {
    const c = find(id)
    if (!['npx', 'uvx', 'binary'].includes(c.install)) throw new Error('this agent is not in the ACP Registry; install it yourself')
    await wait()
    Object.assign(c, { installed: true, update: false, launch: c.install === 'binary' ? { program: `C:/…/agents/${id}/${id}.exe`, args: ['acp'], env: {} } : npx(`${id}@${c.version}`, '--acp') })
    return list()
  },
  uninstallAgent: async (id: string) => { Object.assign(find(id), { installed: false, update: false, launch: null }); return list() },
})
