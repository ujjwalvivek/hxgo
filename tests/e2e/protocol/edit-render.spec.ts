// What a frame says about how to draw: highlight spans, UTF-16 columns, tabs, git diff gutter.
import { readDisk, scratch, writeDisk } from '../lib/env'
import { MAIN_RS_HEAD } from '../lib/fixtures'
import { expect, test } from '../lib/test'

const CLASSES = ['keyword', 'string', 'comment', 'function', 'type', 'number', 'constant', 'variable', 'builtin', 'property',
  'punctuation', 'operator', 'attribute', 'tag', 'macro', 'namespace', 'label', 'escape', 'special', 'error']

const spanAt = (hl: [number, number, string][], from: number, to: number) => hl.find(([a, b]) => a <= from && b >= to)?.[2]

test('rust highlight spans: sorted, non-overlapping, known classes, inside the line', async ({ ed }) => {
  const f = await ed.open(scratch('hl.rs', MAIN_RS_HEAD))
  let total = 0
  for (const l of f.lines) {
    let end = 0
    for (const [a, b, c] of l.hl) {
      expect(CLASSES, `class ${c} on line ${l.n}`).toContain(c)
      expect(a).toBeGreaterThanOrEqual(end)
      expect(b).toBeGreaterThan(a)
      expect(b).toBeLessThanOrEqual(l.text.length)
      end = b
      total++
    }
  }
  expect(total).toBeGreaterThan(10)
})

test('rust highlight classes land on the right tokens', async ({ ed }) => {
  await ed.open(scratch('hl2.rs', MAIN_RS_HEAD))
  const L = (n: number) => ed.line(n)!
  expect(spanAt(L(0).hl, 0, 3)).toBe('keyword') // use
  expect(spanAt(L(2).hl, 0, 2)).toBe('keyword') // fn
  const m = L(2).text.indexOf('main')
  expect(spanAt(L(2).hl, m, m + 4)).toBe('function')
  const s = L(3).text.indexOf('"notes.txt"')
  expect(spanAt(L(3).hl, s, s + 11)).toBe('string')
  const mac = L(5).text.indexOf('anyhow!')
  expect(spanAt(L(5).hl, mac, mac + 6)).toBe('macro')
  const r = L(2).text.indexOf('Result')
  expect(spanAt(L(2).hl, r, r + 6)).toBe('type')
})

test('columns are UTF-16 code units (emoji, CJK)', async ({ ed }) => {
  const p = scratch('utf16.rs', 'fn f() { let s = "😀漢😀"; let n = 42; }\n')
  await ed.open(p)
  const t = ed.line(0)!.text
  expect(t).toBe('fn f() { let s = "😀漢😀"; let n = 42; }')
  const i = t.indexOf('42') // JS index == UTF-16 offset
  expect(spanAt(ed.line(0)!.hl, i, i + 2)).toBe('number')
  const s = t.indexOf('"😀')
  expect(spanAt(ed.line(0)!.hl, s, t.indexOf('";') + 1)).toBe('string')
  // tap after the first emoji, type, check the byte that landed on disk
  await ed.tap(0, t.indexOf('漢'))
  expect(ed.primary.c).toBe(t.indexOf('漢'))
  await ed.cmd('insert_mode'); await ed.input('X'); await ed.cmd('normal_mode')
  await ed.command('w')
  expect(readDisk(p)).toBe('fn f() { let s = "😀X漢😀"; let n = 42; }\n')
})

test('selections and status.pos use UTF-16 too', async ({ ed }) => {
  await ed.open(scratch('utf16sel.txt', '😀😀 word\n'))
  await ed.tap(0, 5)
  expect(ed.primary.c).toBe(5)
  expect(ed.frame.status.pos).toBe('1:6')
  await ed.cmd('select_textobject_inner:w')
  expect(ed.frame.sels.find((s) => s.l === 0)).toMatchObject({ from: 5, to: 9 })
})

test('tabs are sent raw, not expanded', async ({ ed }) => {
  await ed.open(scratch('tabs.txt', '\tindented\n\t\ttwice\n'))
  expect(ed.line(0)!.text).toBe('\tindented')
  expect(ed.line(1)!.text).toBe('\t\ttwice')
  await ed.tap(1, 2)
  expect(ed.primary.c).toBe(2)
})

test('no line ending in line text (LF and CRLF)', async ({ ed }) => {
  await ed.open(scratch('eol.txt', 'a\r\nb\nc\r\n'))
  expect(ed.frame.lines.slice(0, 3).map((l) => l.text)).toEqual(['a', 'b', 'c'])
})

test('git diff gutter vs HEAD: mod and add', async ({ ed }) => {
  const mark = ed.log.length
  await ed.open('alpha/src/main.rs')
  // the diff may be computed in the background: allow a follow-up frame
  const f = await ed.waitFor<any>((m) => m.t === 'frame' && m.doc.path === 'alpha/src/main.rs' && m.lines.some((l: any) => l.diff), mark, 3000)
  const by = (n: number) => f.lines.find((l: any) => l.n === n)!
  expect(by(0).diff).toBeNull()
  expect(by(3).diff).toBe('mod')
  expect(by(8).text).toBe('        // printed')
  expect(by(8).diff).toBe('add')
  expect(by(9).diff).toBeNull()
})

test('git diff gutter updates after an edit (debounced), del marks the line below', async ({ ed }) => {
  await ed.open('alpha/src/main.rs')
  try {
    await ed.tap(0, 0)
    let mark = ed.log.length
    await ed.cmd('insert_mode'); await ed.input('// top\n'); await ed.cmd('normal_mode')
    await ed.waitFor((m) => m.t === 'frame' && m.lines[0]?.diff === 'add', mark, 4000)
    await ed.cmd('undo')
    await ed.tap(0, 0)
    mark = ed.log.length
    await ed.cmds('extend_line_below', 'delete_selection') // removes `use std::fs;`
    const f = await ed.waitFor<any>((m) => m.t === 'frame' && m.lines[0]?.diff === 'del', mark, 4000)
    expect(f.lines[0].text).toBe('')
  } finally {
    await ed.command('q!')
  }
  expect(readDisk('alpha/src/main.rs')).toContain('notes.md') // untouched on disk
})

test('files outside git have no diff marks', async ({ ed }) => {
  const f = await ed.open(scratch('nogit.txt', 'a\nb\n'))
  expect(f.lines.every((l) => l.diff === null)).toBe(true)
})

test('diagnostics are well formed and agree with the line marks and counts', async ({ ed }) => {
  const f = await ed.open('alpha/src/main.rs')
  const sev = ['error', 'warning', 'info', 'hint']
  for (const d of f.diags as any[]) {
    expect(d).toMatchObject({ l: expect.any(Number), from: expect.any(Number), to: expect.any(Number), msg: expect.any(String) })
    expect(sev).toContain(d.sev)
  }
  for (const l of f.lines) {
    const here = (f.diags as any[]).filter((d) => d.l === l.n)
    if (!here.length) expect(l.diag).toBeNull()
    else expect(sev).toContain(l.diag)
  }
  expect(f.status.diags.e).toBeGreaterThanOrEqual((f.diags as any[]).filter((d) => d.sev === 'error' && f.lines.some((l) => l.n === d.l)).length)
})

test('LSP reports a type error (opt-in: HXGO_E2E_LSP=1, needs rust-analyzer)', async ({ ed }) => {
  test.skip(!process.env.HXGO_E2E_LSP, 'set HXGO_E2E_LSP=1 when rust-analyzer is installed')
  test.setTimeout(90_000)
  // a crate of its own: rust-analyzer only checks files in a crate's module tree, and alpha's
  // working tree must stay as the fixture made it
  writeDisk('beta/ra/Cargo.toml', '[package]\nname = "ra"\nversion = "0.1.0"\nedition = "2021"\n')
  writeDisk('beta/ra/src/lib.rs', 'pub fn f() -> i32 {\n    "not a number"\n}\n')
  try {
    const mark = ed.log.length
    await ed.open('beta/ra/src/lib.rs')
    const f = await ed.waitFor<any>((m) => m.t === 'frame' && m.doc.path === 'beta/ra/src/lib.rs' && m.diags.some((d: any) => d.sev === 'error'), mark, 80_000)
    expect(f.lines.find((l: any) => l.n === 1).diag).toBe('error')
    expect(f.status.diags.e).toBeGreaterThan(0)
  } finally { await ed.command('q!') }
})

test('status.sel names: "" when collapsed, "line" for whole lines', async ({ ed }) => {
  await ed.open(scratch('selname.txt', 'abc\ndef\n'))
  expect(ed.frame.status.sel).toBe('')
  await ed.cmd('extend_line_below')
  expect(ed.frame.status.sel).toBe('line')
})
