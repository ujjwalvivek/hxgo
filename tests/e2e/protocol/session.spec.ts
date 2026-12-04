// Single active client (services 87f4e54): only requests that carry a client id are limited
// (?client= on sockets, X-Hxgo-Client on fetches).
import WebSocket from 'ws'
import { hfetch, sleep, wsBase, wsOpts } from '../lib/env'
import { expect, test } from '../lib/test'

test.describe.configure({ mode: 'serial' })

type Sock = { ws: WebSocket; msgs: any[]; closed: Promise<number> }
function connect(q: string): Promise<Sock> {
  const ws = new WebSocket(`${wsBase()}/ws/events?${q}`, wsOpts())
  const msgs: any[] = []
  ws.on('message', (d) => { try { msgs.push(JSON.parse(d.toString())) } catch {} })
  const closed = new Promise<number>((r) => ws.on('close', (code) => r(code)))
  return new Promise((res, rej) => { ws.once('open', () => res({ ws, msgs, closed })); ws.once('error', rej) })
}
const uid = (s: string) => `e2e-${s}-${Date.now().toString(36)}`

// Every test's `a` takes over: the previous test's holder keeps the slot for 30 s after it closes.
test('a second client is told busy and closed with 4409', async () => {
  const a = await connect(`client=${uid('a')}&takeover=1`)
  try {
    await sleep(200)
    const b = await connect(`client=${uid('b')}`)
    expect(await Promise.race([b.closed, sleep(3000).then(() => -1)])).toBe(4409)
    expect(b.msgs).toContainEqual(expect.objectContaining({ t: 'busy' }))
    expect(a.ws.readyState).toBe(WebSocket.OPEN)
  } finally { a.ws.close(); await a.closed }
})

test('a second client is refused over HTTP with 409 busy', async () => {
  const a = await connect(`client=${uid('a')}&takeover=1`)
  try {
    await sleep(200)
    const r = await hfetch('/api/projects', { headers: { 'x-hxgo-client': uid('b') } })
    expect(r.status).toBe(409)
    expect(JSON.stringify(await r.json())).toContain('busy')
    // requests without a client id are not limited
    expect((await hfetch('/api/projects')).status).toBe(200)
  } finally { a.ws.close(); await a.closed }
})

test('takeover evicts the old holder with 4410', async () => {
  const a = await connect(`client=${uid('a')}&takeover=1`)
  await sleep(200)
  const bid = uid('b')
  const b = await connect(`client=${bid}&takeover=1`)
  try {
    expect(await Promise.race([a.closed, sleep(3000).then(() => -1)])).toBe(4410)
    expect(a.msgs).toContainEqual(expect.objectContaining({ t: 'evicted' }))
    expect(b.ws.readyState).toBe(WebSocket.OPEN)
    expect((await hfetch('/api/projects', { headers: { 'x-hxgo-client': bid } })).status).toBe(200)
  } finally { b.ws.close(); await b.closed }
})

// The holder keeps the slot for 30 s after its last socket closes (a phone that slept), and its
// own client id is always let back in.
test('a disconnected holder keeps the slot and gets back in', async () => {
  const aid = uid('a')
  const a = await connect(`client=${aid}&takeover=1`)
  await sleep(200)
  a.ws.close(); await a.closed
  await sleep(300)
  const b = await connect(`client=${uid('b')}`)
  expect(await Promise.race([b.closed, sleep(3000).then(() => -1)])).toBe(4409)
  const again = await connect(`client=${aid}`)
  try {
    await sleep(500)
    expect(again.ws.readyState).toBe(WebSocket.OPEN)
  } finally { again.ws.close(); await again.closed }
})
