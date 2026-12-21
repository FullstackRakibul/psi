// Browser stand-in for the Agents list: a few cards shaped like psi-core's
// catalogue, with Install and Uninstall that only flip flags.

import type { AgentCard, AgentList } from './types'

const base = { description: '', version: null, icon: null, website: null, installed: false, update: false, selfApproves: false, terminal: false, hint: null, launch: null }
const npx = (pkg: string, ...args: string[]) => ({ program: 'npx', args: ['-y', pkg, ...args], env: {} })

const cards: AgentCard[] = [
  { ...base, id: 'pandulipi', name: 'pandulipi', description: "Oddity's coding agent, through your odd_… key.", license: 'MIT', free: true, route: 'oddity', source: 'starter', install: 'manual', installed: true, launch: { program: 'agent', args: ['acp'], env: {} }, hint: 'Comes with the Oddity CLI.' },
  { ...base, id: 'opencode', name: 'OpenCode', description: 'The open source coding agent.', version: '1.17.11', license: 'MIT', free: true, route: 'both', source: 'registry', install: 'binary' },
  { ...base, id: 'goose', name: 'goose', description: 'A local, extensible, open source AI agent.', version: '1.30.0', license: 'Apache-2.0', free: true, route: 'both', source: 'registry', install: 'binary', installed: true, update: true, launch: { program: 'C:/…/goose.exe', args: ['acp'], env: {} } },
  { ...base, id: 'qwen-code', name: 'Qwen Code', description: "Alibaba's Qwen coding assistant.", version: '0.16.0', license: 'Apache-2.0', free: true, route: 'own', source: 'registry', install: 'npx' },
  { ...base, id: 'gemini', name: 'Gemini CLI', description: "Google's official CLI for Gemini.", version: '0.42.0', license: 'Apache-2.0', free: true, route: 'own', source: 'custom', install: 'manual', installed: true, launch: { program: 'gemini', args: ['--acp'], env: {} } },
  { ...base, id: 'github-copilot-cli', name: 'GitHub Copilot', description: 'Needs a GitHub Copilot plan.', version: '1.0.129', license: 'proprietary', free: false, route: 'own', source: 'registry', install: 'npx', selfApproves: true },
  { ...base, id: 'claude-acp', name: 'Claude Agent', description: 'ACP wrapper for the Claude Agent SDK.', version: '0.118.1', license: 'proprietary', free: false, route: 'own', source: 'registry', install: 'npx' },
  { ...base, id: 'fast-agent', name: 'fast-agent', description: 'Code and build agents with comprehensive multi-provider support.', version: '0.6.10', license: 'Apache-2.0', free: true, route: 'own', source: 'registry', install: 'uvx' },
  { ...base, id: 'cortex-code', name: 'Cortex Code', description: 'Snowflake Cortex coding agent.', version: '1.0.0', license: 'proprietary', free: false, route: 'own', source: 'registry', install: 'unavailable', hint: 'No checked build for this computer in the registry.' },
  { ...base, id: 'aider', name: 'aider', description: 'AI pair programming in your terminal.', license: 'Apache-2.0', free: true, route: 'both', source: 'starter', install: 'manual', terminal: true, launch: { program: 'aider', args: [], env: {} }, hint: 'Install it yourself: python -m pip install aider-install && aider-install' },
]

const list = (): AgentList => ({ cards: cards.map(c => ({ ...c })), notice: null })
const find = (id: string) => { const c = cards.find(x => x.id === id); if (!c) throw new Error(`unknown agent ${id}`); return c }
const wait = () => new Promise(r => setTimeout(r, 900))

export const agentMethods = () => ({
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
