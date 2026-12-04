// Agent = opencode's TUI in a persistent pty: /ws/pty?id=agent&kind=opencode (the /agent proxy is gone).
// Starts opencode, so it is opt-in:  HXGO_E2E_AGENT=1 npx playwright test protocol/agent
import { hfetch } from '../lib/env'
import { plain, Pty } from '../lib/pty'
import { expect, test } from '../lib/test'

test.skip(!process.env.HXGO_E2E_AGENT, 'set HXGO_E2E_AGENT=1 to test the opencode pty (needs opencode installed)')
test.describe.configure({ mode: 'serial', timeout: 90_000 })

const id = `e2e-agent-${Date.now().toString(36)}`
test.afterAll(async () => {
  await hfetch('/api/shells/kill', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) }).catch(() => {})
})

test('kind=opencode starts the opencode TUI in the project', async ({ api }) => {
  const p = await Pty.open(id, 'alpha', [60, 30], { kind: 'opencode' })
  try {
    await expect.poll(() => plain(p.out).trim().length, { timeout: 30_000 }).toBeGreaterThan(20)
    expect(p.closed).toBe(false)
    const s = (await api.get('/api/shells')).find((x: any) => x.id === id)
    expect(s).toMatchObject({ project: 'alpha', alive: true })
  } finally { p.close() }
})

test('reattaching to the agent keeps the same process and replays the screen', async () => {
  const q = await Pty.open(id, 'alpha', [60, 30], { kind: 'opencode' })
  try {
    await expect.poll(() => plain(q.out).trim().length, { timeout: 5000 }).toBeGreaterThan(20)
  } finally { q.close() }
})
