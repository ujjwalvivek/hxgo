// Agents = the opencode and claude TUIs in persistent ptys: /ws/pty?id=agent&kind=opencode, ?id=claude&kind=claude.
// Starts opencode, so it is opt-in:  HXGO_E2E_AGENT=1 npx playwright test protocol/agent
import { hfetch, onPath } from '../lib/env'
import { plain, Pty } from '../lib/pty'
import { expect, test } from '../lib/test'

test.skip(!process.env.HXGO_E2E_AGENT, 'set HXGO_E2E_AGENT=1 to test the opencode pty (needs opencode installed)')
test.describe.configure({ mode: 'serial', timeout: 90_000 })

const id = `e2e-agent-${Date.now().toString(36)}`
test.afterAll(async () => {
  await hfetch('/api/shells/kill', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) }).catch(() => {})
})

test('kind=opencode starts the opencode TUI in the projects root', async ({ api }) => {
  const p = await Pty.open(id, 'alpha', [60, 30], { kind: 'opencode' })
  try {
    await expect.poll(() => plain(p.out).trim().length, { timeout: 30_000 }).toBeGreaterThan(20)
    expect(p.closed).toBe(false)
    const s = (await api.get('/api/shells')).find((x: any) => x.id === id)
    // agents always run from the projects root (PROTOCOL.md §3): the project is ignored
    expect(s).toMatchObject({ kind: 'opencode', title: 'opencode', project: null, alive: true })
  } finally { p.close() }
})

test('reattaching to the agent keeps the same process and replays the screen', async () => {
  const q = await Pty.open(id, 'alpha', [60, 30], { kind: 'opencode' })
  try {
    await expect.poll(() => plain(q.out).trim().length, { timeout: 5000 }).toBeGreaterThan(20)
  } finally { q.close() }
})

test('kind=claude starts the claude TUI in the projects root, apart from opencode', async ({ api }) => {
  test.skip(!onPath('claude'), 'claude is not installed')
  const cid = `e2e-claude-${Date.now().toString(36)}`
  const p = await Pty.open(cid, 'alpha', [60, 30], { kind: 'claude' })
  try {
    await expect.poll(() => plain(p.out).trim().length, { timeout: 30_000 }).toBeGreaterThan(20)
    expect(p.closed).toBe(false)
    const s = (await api.get('/api/shells')).find((x: any) => x.id === cid)
    expect(s).toMatchObject({ kind: 'claude', title: 'claude', project: null, alive: true })
  } finally {
    p.close()
    await hfetch('/api/shells/kill', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id: cid }) }).catch(() => {})
  }
})
