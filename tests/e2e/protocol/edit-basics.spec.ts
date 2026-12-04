// /ws/edit: hello, frames, open, viewport, tap, scroll, resize, session persistence.
import { Edit } from '../lib/edit'
import { readDisk, scratch } from '../lib/env'
import { expect, test } from '../lib/test'

const T = 'one two three\nfour five\n    six seven\n'
const many = (n: number) => Array.from({ length: n }, (_, i) => `line ${i}`).join('\n') + '\n'

test('hello answers with a full frame', async ({ ed }) => {
  const f = ed.frame
  expect(f.t).toBe('frame')
  expect(typeof f.ack).toBe('number')
  expect(['normal', 'insert']).toContain(f.mode)
  expect(f.doc).toMatchObject({ name: expect.any(String), modified: expect.any(Boolean), lines: expect.any(Number) })
  expect(Array.isArray(f.lines)).toBe(true)
  expect(f.cursors.filter((c) => c.primary)).toHaveLength(1)
  expect(f.status).toMatchObject({ pos: expect.any(String), sel: expect.any(String), sels: expect.any(Number), msg: expect.any(String) })
  expect(f.status.diags).toMatchObject({ e: expect.any(Number), w: expect.any(Number) })
  expect(Array.isArray(f.diags)).toBe(true)
})

test('open shows the file, unmodified, cursor at the start', async ({ ed }) => {
  const p = scratch('open.txt', T)
  const f = await ed.open(p)
  expect(f.doc).toMatchObject({ path: p, name: p.split('/').pop(), project: 'beta', modified: false })
  expect([3, 4]).toContain(f.doc.lines) // helix counts the empty line after a trailing newline
  expect(f.lines.slice(0, 3).map((l) => l.text)).toEqual(['one two three', 'four five', '    six seven'])
  expect(f.lines.map((l) => l.n).slice(0, 3)).toEqual([0, 1, 2])
  expect(ed.primary).toMatchObject({ l: 0, c: 0 })
  expect(f.mode).toBe('normal')
})

test('open a rust file reports lang and project', async ({ ed }) => {
  const f = await ed.open('alpha/src/lib.rs')
  expect(f.doc).toMatchObject({ path: 'alpha/src/lib.rs', name: 'lib.rs', project: 'alpha', lang: 'rust' })
})

test('open with a line jumps there and keeps it on screen', async ({ ed }) => {
  const p = scratch('jump.txt', many(300))
  const f = await ed.open(p, 150)
  expect(ed.primary.l).toBe(150)
  expect(f.top).toBeLessThanOrEqual(150)
  expect(f.lines.some((l) => l.n === 150 && l.text === 'line 150')).toBe(true)
})

test('open switches back to an already open buffer without losing edits', async ({ ed }) => {
  const a = scratch('switch-a.txt', 'aaa\n')
  const b = scratch('switch-b.txt', 'bbb\n')
  await ed.open(a)
  await ed.cmd('insert_mode'); await ed.input('X'); await ed.cmd('normal_mode')
  await ed.open(b)
  const f = await ed.open(a)
  expect(f.lines[0].text).toBe('Xaaa')
  expect(f.doc.modified).toBe(true)
  await ed.command('w')
})

test('open refuses a path outside the projects root', async ({ ed }) => {
  const p = scratch('stay.txt', 'stay\n')
  await ed.open(p)
  const mark = ed.log.length
  await ed.send({ t: 'open', path: '../../../../Windows/win.ini' })
  expect(ed.frame.doc.path).toBe(p)
  expect(ed.msgsSince(mark).some((m) => m.level === 'error')).toBe(true)
})

test('status.pos is the primary cursor, 1-based', async ({ ed }) => {
  await ed.open(scratch('pos.txt', T))
  await ed.tap(1, 3)
  expect(ed.primary).toMatchObject({ l: 1, c: 3 })
  expect(ed.frame.status.pos).toBe('2:4')
})

test('frame carries lines top..top+rows+8, contiguous', async ({ ed }) => {
  await ed.resize(20)
  const f = await ed.open(scratch('window.txt', many(200)))
  expect(f.lines.length).toBeLessThanOrEqual(28)
  expect(f.lines.length).toBeGreaterThanOrEqual(21)
  expect(f.lines[0].n).toBe(f.top)
  f.lines.forEach((l, i) => expect(l.n).toBe(f.top + i))
  f.lines.forEach((l) => expect(l.text).toBe(`line ${l.n}`))
  await ed.resize(30)
})

test('resize changes how many lines come back', async ({ ed }) => {
  await ed.open(scratch('resize.txt', many(100)))
  const small = await ed.resize(5)
  expect(small.lines.length).toBeLessThanOrEqual(13)
  const big = await ed.resize(40)
  expect(big.lines.length).toBeGreaterThan(small.lines.length)
  expect(big.lines.length).toBeLessThanOrEqual(48)
  await ed.resize(30)
})

test('scroll sets the first visible line', async ({ ed }) => {
  await ed.open(scratch('scroll.txt', many(200)))
  const f = await ed.scroll(50)
  expect(f.top).toBe(50)
  expect(f.lines[0]).toMatchObject({ n: 50, text: 'line 50' })
})

test('tap moves the cursor and collapses to one selection', async ({ ed }) => {
  await ed.open(scratch('tap.txt', T))
  await ed.cmd('select_all')
  const f = await ed.tap(2, 6)
  expect(f.cursors).toHaveLength(1)
  expect(ed.primary).toMatchObject({ l: 2, c: 6 })
  expect(f.status.sels).toBe(1)
  expect(f.status.sel).toBe('')
})

test('tap in insert mode stays in insert and types there', async ({ ed }) => {
  const p = scratch('tapins.txt', T)
  await ed.open(p)
  await ed.cmd('insert_mode')
  const f = await ed.tap(1, 4)
  expect(f.mode).toBe('insert')
  await ed.input('_')
  expect(ed.line(1)!.text).toBe('four_ five')
  await ed.cmd('normal_mode'); await ed.command('w')
  expect(readDisk(p)).toBe('one two three\nfour_ five\n    six seven\n')
})

test('unknown command gives a warn msg naming it', async ({ ed }) => {
  const mark = ed.log.length
  await ed.cmd('frobnicate_the_doc')
  const m = ed.msgsSince(mark)
  expect(m).toContainEqual({ t: 'msg', level: 'warn', text: 'unknown command frobnicate_the_doc' })
})

test('goto_definition answers (jump or a message), never hangs', async ({ ed }) => {
  await ed.open('alpha/src/lib.rs')
  await ed.tap(1, 4)
  const before = JSON.stringify(ed.primary)
  const mark = ed.log.length
  ed.ws.send(JSON.stringify({ t: 'cmd', name: 'goto_definition', count: 1 }))
  // with a language server the answer comes later (a jump or a message); without one, a message at once
  await ed.waitFor((m) => m.t === 'msg' || (m.t === 'frame' && (m.status?.msg || JSON.stringify(m.cursors?.find((c: any) => c.primary) ?? m.cursors?.[0]) !== before)), mark, 20_000)
})

test('state survives a reconnect (phone slept)', async ({ ed }) => {
  const p = scratch('persist.txt', T)
  await ed.open(p)
  await ed.tap(2, 5)
  ed.close()
  const again = await Edit.open()
  try {
    expect(again.frame.doc.path).toBe(p)
    expect(again.primary).toMatchObject({ l: 2, c: 5 })
  } finally { again.close() }
})

test('a second client also receives frames', async ({ ed }) => {
  const p = scratch('two.txt', T)
  await ed.open(p)
  const other = await Edit.open()
  try {
    const mark = other.log.length
    await ed.tap(1, 2)
    const f = await other.waitFor<any>((m) => m.t === 'frame' && m.cursors.some((c: any) => c.l === 1 && c.c === 2), mark)
    expect(f.doc.path).toBe(p)
  } finally { other.close() }
})

test('malformed messages do not kill the socket', async ({ ed }) => {
  ed.ws.send('not json')
  ed.ws.send(JSON.stringify({ t: 'nope' }))
  ed.ws.send(JSON.stringify({ t: 'tap', line: 'x' }))
  await ed.sync()
  expect(ed.ws.readyState).toBe(1)
})
