// /ws/edit `command` (typed `:` lines) and the buffer list.
import { readDisk, scratch, writeDisk } from '../lib/env'
import { expect, test } from '../lib/test'

const T = 'one\ntwo\nthree\n'

async function dirty(ed: any, p: string, text = 'X') {
  await ed.open(p)
  await ed.tap(0, 0) // a reopened buffer keeps its cursor
  await ed.cmd('insert_mode'); await ed.input(text); await ed.cmd('normal_mode')
  expect(ed.frame.doc.modified).toBe(true)
}

test(':w saves, clears modified, says saved', async ({ ed }) => {
  const p = scratch('w.txt', T)
  await dirty(ed, p)
  const m = await ed.commandMsgs('w')
  expect(readDisk(p)).toBe('X' + T)
  expect(ed.frame.doc.modified).toBe(false)
  expect(m.some((x) => x.level === 'info' && x.text.includes('saved') && x.text.includes(p))).toBe(true)
})

test(':write and :w! save too', async ({ ed }) => {
  const p = scratch('write.txt', T)
  await dirty(ed, p, 'A')
  await ed.command('write')
  expect(readDisk(p)).toBe('A' + T)
  await dirty(ed, p, 'B')
  await ed.command('w!')
  expect(readDisk(p)).toBe('BA' + T)
})

test(':w keeps CRLF line endings', async ({ ed }) => {
  const p = scratch('crlf.txt', 'a\r\nb\r\n')
  await ed.open(p)
  expect(ed.line(0)!.text).toBe('a')
  await ed.tap(1, 0)
  await ed.cmd('insert_mode'); await ed.input('B'); await ed.key('Enter'); await ed.input('c'); await ed.cmd('normal_mode')
  await ed.command('w')
  expect(readDisk(p)).toBe('a\r\nB\r\ncb\r\n')
})

test(':<number> goes to that 1-based line', async ({ ed }) => {
  await ed.open(scratch('num.txt', T))
  await ed.command('3')
  expect(ed.primary.l).toBe(2)
})

test(':e and :open open files; :e on a missing file makes a new buffer that saves', async ({ ed }) => {
  const a = scratch('e1.txt', T)
  const b = scratch('e2.txt', 'bee\n')
  await ed.command(`e ${a}`)
  expect(ed.frame.doc.path).toBe(a)
  await ed.command(`open ${b}`)
  expect(ed.frame.doc.path).toBe(b)
  const c = b.replace('e2.txt', 'e3-new.txt')
  await ed.command(`e ${c}`)
  expect(ed.frame.doc.path).toBe(c)
  await ed.cmd('insert_mode'); await ed.input('fresh'); await ed.cmd('normal_mode')
  await ed.command('w')
  expect(readDisk(c)).toMatch(/^fresh\n?$/)
})

test(':new makes a scratch buffer and :w on it is an error', async ({ ed }) => {
  await ed.command('new')
  expect(ed.frame.doc.path).toBeNull()
  expect(ed.frame.doc.lines).toBeLessThanOrEqual(1)
  await ed.cmd('insert_mode'); await ed.input('tmp'); await ed.cmd('normal_mode')
  const m = await ed.commandMsgs('w')
  expect(m.some((x) => x.level === 'error')).toBe(true)
  await ed.command('q!')
})

test(':q refuses a modified buffer, :q! discards it', async ({ ed }) => {
  const p = scratch('q.txt', T)
  await dirty(ed, p)
  const m = await ed.commandMsgs('q')
  expect(m.some((x) => x.level === 'error')).toBe(true)
  expect(ed.frame.doc.path).toBe(p)
  await ed.command('q!')
  expect(ed.frame.doc.path).not.toBe(p)
  expect(readDisk(p)).toBe(T)
  const b = await ed.buffers()
  expect(b.items.map((i) => i.path)).not.toContain(p)
})

test(':q and :close close a clean buffer', async ({ ed }) => {
  const p1 = scratch('close1.txt', T)
  const p2 = scratch('close2.txt', T)
  await ed.open(p1); await ed.command('q')
  await ed.open(p2); await ed.command('close')
  const paths = (await ed.buffers()).items.map((i) => i.path)
  expect(paths).not.toContain(p1)
  expect(paths).not.toContain(p2)
})

test(':wq and :x save and close', async ({ ed }) => {
  for (const c of ['wq', 'x']) {
    const p = scratch(`${c}.txt`, T)
    await dirty(ed, p, c)
    await ed.command(c)
    expect(readDisk(p)).toBe(c + T)
    expect((await ed.buffers()).items.map((i) => i.path)).not.toContain(p)
  }
})

test(':reload takes the disk version', async ({ ed }) => {
  const p = scratch('reload.txt', T)
  await dirty(ed, p)
  writeDisk(p, 'from disk\n')
  await ed.command('reload')
  expect(ed.line(0)!.text).toBe('from disk')
  expect(ed.frame.doc.modified).toBe(false)
})

test(':buffers / :ls answer with the buffer list', async ({ ed }) => {
  const p = scratch('ls.txt', T)
  await ed.open(p)
  for (const c of ['buffers', 'ls']) {
    const mark = ed.log.length
    await ed.command(c)
    const got = ed.log.slice(mark).filter((m) => (m.t === 'buffers' || m.t === 'msg'))
    // first entry is the reply to the command; the sync barrier adds a trailing `buffers`
    expect(got.length).toBeGreaterThanOrEqual(2)
    expect(JSON.stringify(got[0])).toContain('ls.txt')
  }
})

test(':set wrap is accepted silently; unknown commands are errors', async ({ ed }) => {
  const ok = await ed.commandMsgs('set wrap')
  expect(ok.filter((m) => m.level === 'error')).toEqual([])
  const bad = await ed.commandMsgs('frobnicate')
  expect(bad.some((m) => m.level === 'error')).toBe(true)
})

test('buffers lists open files with exactly one current', async ({ ed }) => {
  const a = scratch('buf-a.txt', T)
  const b = scratch('buf-b.txt', T)
  await ed.open(a)
  await dirty(ed, b)
  const r = await ed.buffers()
  const ia = r.items.find((i) => i.path === a)!
  const ib = r.items.find((i) => i.path === b)!
  expect(ia).toMatchObject({ name: a.split('/').pop(), modified: false, current: false })
  expect(ib).toMatchObject({ modified: true, current: true })
  expect(r.items.filter((i) => i.current)).toHaveLength(1)
  await ed.command('q!')
})
