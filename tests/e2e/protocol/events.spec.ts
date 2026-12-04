// GET /ws/events (PROTOCOL.md §2 "Live events").
import WebSocket from 'ws'
import { sleep, writeDisk, wsBase, wsOpts } from '../lib/env'
import { expect, test } from '../lib/test'

async function listen() {
  const ws = new WebSocket(`${wsBase()}/ws/events`, wsOpts())
  const got: any[] = []
  ws.on('message', (d) => got.push(JSON.parse(d.toString())))
  await new Promise((r) => ws.once('open', r))
  await sleep(200)
  return { ws, got, paths: () => got.filter((m) => m.t === 'fs_changed').flatMap((m) => m.paths as string[]) }
}

test('fs_changed reports wire paths with forward slashes', async () => {
  const l = await listen()
  try {
    const p = `alpha/src/ev-${Date.now()}.rs`
    writeDisk(p, 'x')
    await expect.poll(l.paths, { timeout: 3000 }).toContain(p)
    const m = l.got.find((x) => x.t === 'fs_changed')
    expect(Object.keys(m).sort()).toEqual(['paths', 't'])
    expect(l.paths().every((x) => !x.includes('\\') && !/^[A-Za-z]:/.test(x))).toBe(true)
  } finally { l.ws.close() }
})

test('changes under ignored dirs are filtered out', async () => {
  const l = await listen()
  try {
    writeDisk(`alpha/target/debug/ev-${Date.now()}.o`, 'x')
    writeDisk(`alpha/node_modules/pkg/ev-${Date.now()}.js`, 'x')
    const marker = `beta/ev-marker-${Date.now()}.txt`
    writeDisk(marker, 'x')
    await expect.poll(l.paths, { timeout: 3000 }).toContain(marker)
    await sleep(400)
    expect(l.paths().filter((p) => /\/(target|node_modules|\.git)\//.test(p))).toEqual([])
  } finally { l.ws.close() }
})

test('bursts are debounced', async () => {
  const l = await listen()
  try {
    const p = `beta/ev-burst-${Date.now()}.txt`
    for (let i = 0; i < 20; i++) { writeDisk(p, String(i)); await sleep(5) }
    await expect.poll(l.paths, { timeout: 3000 }).toContain(p)
    await sleep(500)
    const n = l.got.filter((m) => m.t === 'fs_changed' && m.paths.includes(p)).length
    expect(n).toBeLessThanOrEqual(3)
  } finally { l.ws.close() }
})

test('every event is one of the documented shapes', async () => {
  const l = await listen()
  try {
    writeDisk(`beta/ev-shape-${Date.now()}.txt`, 'x')
    await sleep(1000)
    for (const m of l.got) expect(['fs_changed', 'git_changed', 'saved']).toContain(m.t)
  } finally { l.ws.close() }
})
