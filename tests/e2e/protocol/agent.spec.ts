// /agent/* reverse proxy to `opencode serve` (PROTOCOL.md §4). Starts opencode, so it is opt-in:
//   HXGO_E2E_AGENT=1 npx playwright test protocol/agent
import path from 'node:path'
import { hfetch, ROOT } from '../lib/env'
import { expect, test } from '../lib/test'

test.skip(!process.env.HXGO_E2E_AGENT, 'set HXGO_E2E_AGENT=1 to test the opencode proxy (needs opencode installed)')
test.describe.configure({ timeout: 90_000 })

const dir = () => encodeURIComponent(path.join(ROOT(), 'alpha'))

test('first request starts opencode lazily and proxies JSON', async () => {
  const r = await hfetch(`/agent/session?directory=${dir()}`)
  expect(r.status).toBe(200)
  expect(Array.isArray(await r.json())).toBe(true)
})

test('SSE /agent/event streams without buffering', async () => {
  const ac = new AbortController()
  const t0 = Date.now()
  const r = await hfetch(`/agent/event?directory=${dir()}`, { signal: ac.signal })
  expect(r.headers.get('content-type')).toContain('text/event-stream')
  const reader = r.body!.getReader()
  const first = await Promise.race([reader.read(), new Promise<never>((_, rej) => setTimeout(() => rej(new Error('no SSE bytes within 5s: buffered?')), 5000))])
  expect(new TextDecoder().decode(first.value)).toMatch(/data:/)
  expect(Date.now() - t0).toBeLessThan(5000)
  ac.abort()
})

test('unknown agent path passes opencode status through', async () => {
  const r = await hfetch(`/agent/definitely-not-real?directory=${dir()}`)
  expect(r.status).toBeGreaterThanOrEqual(400)
  expect(r.status).toBeLessThan(500)
})
