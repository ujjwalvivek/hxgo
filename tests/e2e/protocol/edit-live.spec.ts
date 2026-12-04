// Things that happen without the client asking: disk reloads, acks under load, the saved event.
import WebSocket from 'ws'
import { readDisk, scratch, sleep, writeDisk, wsBase, wsOpts } from '../lib/env'
import { expect, test } from '../lib/test'

test('unmodified buffer reloads when the file changes on disk', async ({ ed }) => {
  const p = scratch('ext.txt', 'before\n')
  await ed.open(p)
  const mark = ed.log.length
  await sleep(300)
  writeDisk(p, 'after (opencode wrote this)\n')
  await ed.waitFor((m) => m.t === 'frame' && m.lines[0]?.text === 'after (opencode wrote this)', mark, 5000)
  const msg = await ed.waitFor((m) => m.t === 'msg' && m.text === `reloaded ${p.split('/').pop()}`, mark, 2000)
  expect(msg.level).toBe('info')
  expect(ed.frame.doc.modified).toBe(false)
})

test('modified buffer is kept and warns when the file changes on disk', async ({ ed }) => {
  const p = scratch('extmod.txt', 'mine\n')
  await ed.open(p)
  await ed.cmd('insert_mode'); await ed.input('!'); await ed.cmd('normal_mode')
  const mark = ed.log.length
  await sleep(300)
  writeDisk(p, 'theirs\n')
  const m = await ed.waitFor((x) => x.t === 'msg' && x.text.includes('changed on disk'), mark, 5000)
  expect(m.level).toBe('warn')
  expect(m.text).toBe(`${p.split('/').pop()} changed on disk (:reload to take theirs)`)
  await ed.sync()
  expect(ed.line(0)!.text).toBe('!mine')
  await ed.command('q!')
})

test('our own :w does not trigger a reload message', async ({ ed }) => {
  const p = scratch('own.txt', 'x\n')
  await ed.open(p)
  await ed.cmd('insert_mode'); await ed.input('y'); await ed.cmd('normal_mode')
  const mark = ed.log.length
  await ed.command('w')
  await sleep(1000)
  await ed.sync()
  expect(ed.msgsSince(mark).filter((m) => /reloaded|changed on disk/.test(m.text))).toEqual([])
})

test('burst typing: acks never go backwards and the last frame acks the last seq', async ({ ed }) => {
  const p = scratch('burst.txt', '\n')
  await ed.open(p)
  await ed.cmd('insert_mode')
  const mark = ed.log.length
  const word = 'thequickbrownfoxjumpsoverthelazydog'
  for (const ch of word) ed.ws.send(JSON.stringify({ t: 'input', seq: ++ed.seq, text: ch }))
  await ed.waitFor((m) => m.t === 'frame' && m.ack === ed.seq, mark, 5000)
  const acks = ed.log.slice(mark).filter((m) => m.t === 'frame').map((m) => m.ack as number)
  for (let i = 1; i < acks.length; i++) expect(acks[i]).toBeGreaterThanOrEqual(acks[i - 1])
  await ed.sync()
  expect(ed.line(0)!.text).toBe(word)
  await ed.cmd('normal_mode'); await ed.command('w')
  expect(readDisk(p)).toBe(word + '\n')
})

test('key and input share one seq counter', async ({ ed }) => {
  await ed.open(scratch('seq.txt', '\n'))
  await ed.cmd('insert_mode')
  await ed.input('ab')
  const f = await ed.key('Backspace')
  expect(f.ack).toBe(ed.seq)
  expect(ed.line(0)!.text).toBe('a')
})

test('/ws/events reports saved for :w', async ({ ed }) => {
  const p = scratch('evsave.txt', 'e\n')
  await ed.open(p)
  const ev = new WebSocket(`${wsBase()}/ws/events`, wsOpts())
  const got: any[] = []
  ev.on('message', (d) => got.push(JSON.parse(d.toString())))
  await new Promise((r) => ev.once('open', r))
  try {
    await ed.cmd('insert_mode'); await ed.input('s'); await ed.cmd('normal_mode')
    await ed.command('w')
    await expect.poll(() => got.find((m) => m.t === 'saved'), { timeout: 3000 }).toEqual({ t: 'saved', path: p })
  } finally { ev.close() }
})
