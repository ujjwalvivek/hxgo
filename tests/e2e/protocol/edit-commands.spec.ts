// /ws/edit `cmd` names, checked against Helix (helix-core) behaviour.
import { readDisk, scratch } from '../lib/env'
import { expect, test } from '../lib/test'

const T = 'one two three\nfour five\n    six seven\n'
const many = (n: number) => Array.from({ length: n }, (_, i) => `line ${i}`).join('\n') + '\n'
const width = (f: { sels: { from: number; to: number }[] }) => f.sels.reduce((a, s) => a + s.to - s.from, 0)

test.describe('movement', () => {
  test('hjkl', async ({ ed }) => {
    await ed.open(scratch('hjkl.txt', T))
    await ed.cmd('move_char_right'); expect(ed.primary).toMatchObject({ l: 0, c: 1 })
    await ed.cmd('move_line_down'); expect(ed.primary).toMatchObject({ l: 1, c: 1 })
    await ed.cmd('move_line_up'); expect(ed.primary).toMatchObject({ l: 0, c: 1 })
    await ed.cmd('move_char_left'); expect(ed.primary).toMatchObject({ l: 0, c: 0 })
    await ed.cmd('move_char_left'); expect(ed.primary).toMatchObject({ l: 0, c: 0 })
  })

  test('count repeats a command', async ({ ed }) => {
    await ed.open(scratch('count.txt', T))
    await ed.cmd('move_line_down', 2)
    expect(ed.primary.l).toBe(2)
    await ed.cmd('move_char_right', 3)
    expect(ed.primary.c).toBe(3)
  })

  test('w selects to the next word start, cursor on the last selected char', async ({ ed }) => {
    await ed.open(scratch('w.txt', T))
    await ed.cmd('move_next_word_start')
    expect(ed.selText(0)).toBe('one ')
    expect(ed.primary).toMatchObject({ l: 0, c: 3 })
    await ed.cmd('move_next_word_start')
    expect(ed.selText(0)).toBe('two ')
    expect(ed.primary).toMatchObject({ l: 0, c: 7 })
  })

  test('b and e', async ({ ed }) => {
    await ed.open(scratch('be.txt', T))
    await ed.cmd('move_next_word_end')
    expect(ed.selText(0)).toBe('one')
    expect(ed.primary.c).toBe(2)
    await ed.tap(0, 9)
    await ed.cmd('move_prev_word_start')
    expect(ed.primary.c).toBe(8)
    expect(ed.selText(0)).toBe('th')
    await ed.cmd('move_prev_word_start')
    expect(ed.primary.c).toBe(4)
  })

  test('line start / end / first non-whitespace', async ({ ed }) => {
    await ed.open(scratch('ends.txt', T))
    await ed.tap(1, 3)
    await ed.cmd('goto_line_end'); expect(ed.primary).toMatchObject({ l: 1, c: 8 })
    await ed.cmd('goto_line_start'); expect(ed.primary).toMatchObject({ l: 1, c: 0 })
    await ed.tap(2, 0)
    await ed.cmd('goto_first_nonwhitespace'); expect(ed.primary).toMatchObject({ l: 2, c: 4 })
  })

  test('gg and ge', async ({ ed }) => {
    await ed.open(scratch('ggge.txt', T))
    await ed.cmd('goto_last_line'); expect(ed.primary.l).toBe(2) // not the empty line after the final \n
    await ed.cmd('goto_file_start'); expect(ed.primary).toMatchObject({ l: 0, c: 0 })
  })

  test('page and half page moves scroll the viewport', async ({ ed }) => {
    await ed.resize(20)
    await ed.open(scratch('pages.txt', many(300)))
    await ed.cmd('page_down')
    expect(ed.frame.top).toBeGreaterThan(0)
    expect(ed.primary.l).toBeGreaterThanOrEqual(15)
    const l1 = ed.primary.l
    await ed.cmd('half_page_down')
    expect(ed.primary.l - l1).toBeGreaterThanOrEqual(7)
    expect(ed.primary.l - l1).toBeLessThanOrEqual(12)
    await ed.cmd('half_page_up')
    await ed.cmd('page_up')
    expect(ed.primary.l).toBeLessThan(5)
    await ed.resize(30)
  })

  test('the cursor never leaves the frame', async ({ ed }) => {
    await ed.resize(10)
    await ed.open(scratch('follow.txt', many(100)))
    for (let i = 0; i < 25; i++) await ed.cmd('move_line_down')
    const f = ed.frame
    expect(f.lines.some((l) => l.n === ed.primary.l)).toBe(true)
    expect(ed.primary.l).toBeLessThan(f.top + 10)
    await ed.resize(30)
  })
})

test.describe('selection', () => {
  test('select_all', async ({ ed }) => {
    await ed.open(scratch('all.txt', T))
    const f = await ed.cmd('select_all')
    expect(f.status.sels).toBe(1)
    expect(f.sels.find((s) => s.l === 0)).toMatchObject({ from: 0 })
    expect(f.sels.some((s) => s.l === 2)).toBe(true)
  })

  test('x selects whole lines, EOL cell included', async ({ ed }) => {
    await ed.open(scratch('x.txt', T))
    await ed.tap(1, 2)
    const f = await ed.cmd('extend_line_below')
    expect(f.sels.filter((s) => s.l === 1)).toEqual([{ l: 1, from: 0, to: 'four five'.length + 1 }])
    expect(f.status.sel).toBe('line')
    const g = await ed.cmd('extend_line_below')
    expect(g.sels.some((s) => s.l === 1)).toBe(true)
    expect(g.sels.some((s) => s.l === 2 && s.to === '    six seven'.length + 1)).toBe(true)
  })

  test('collapse and flip', async ({ ed }) => {
    await ed.open(scratch('flip.txt', T))
    await ed.cmd('move_next_word_start')
    expect(ed.primary.c).toBe(3)
    await ed.cmd('flip_selections')
    expect(ed.primary.c).toBe(0)
    expect(ed.selText(0)).toBe('one ')
    const f = await ed.cmd('collapse_selection')
    expect(width(f)).toBeLessThanOrEqual(1)
    expect(f.status.sel).toBe('')
  })

  test('keep_primary_selection is accepted', async ({ ed }) => {
    await ed.open(scratch('keep.txt', T))
    const m = await ed.cmdMsgs('keep_primary_selection')
    expect(m.filter((x) => x.level !== 'info')).toEqual([])
    expect(ed.frame.status.sels).toBe(1)
  })

  test('text objects: inside/around brackets, quotes, words', async ({ ed }) => {
    await ed.open(scratch('obj.txt', 'call(alpha, beta) and say "hi there" now\n'))
    await ed.tap(0, 7)
    await ed.cmd('select_textobject_inner:(')
    expect(ed.selText(0)).toBe('alpha, beta')
    await ed.tap(0, 7)
    await ed.cmd('select_textobject_around:(')
    expect(ed.selText(0)).toBe('(alpha, beta)')
    await ed.tap(0, 7)
    await ed.cmd('select_textobject_inner:w')
    expect(ed.selText(0)).toBe('alpha')
    await ed.tap(0, 30)
    await ed.cmd('select_textobject_inner:"')
    expect(ed.selText(0)).toBe('hi there')
    await ed.tap(0, 30)
    await ed.cmd('select_textobject_around:"')
    expect(ed.selText(0)).toMatch(/^"hi there"\s?$/)
  })

  test('match_brackets jumps to the partner', async ({ ed }) => {
    const t = 'call(alpha, [beta]) x\n'
    await ed.open(scratch('mm.txt', t))
    await ed.tap(0, 4)
    await ed.cmd('match_brackets')
    expect(ed.primary.c).toBe(t.indexOf(')'))
    await ed.cmd('match_brackets')
    expect(ed.primary.c).toBe(4)
  })

  test('expand/shrink walk the syntax tree with readable names', async ({ ed }) => {
    const p = scratch('expand.rs', readDisk('alpha/src/main.rs'))
    await ed.open(p)
    const line = ed.line(5)!.text
    await ed.tap(5, line.indexOf('read:') + 1)
    const seen: string[] = []
    const widths: number[] = []
    for (let i = 0; i < 8 && !seen.includes('macro call'); i++) {
      const f = await ed.cmd('expand_selection')
      seen.push(f.status.sel)
      widths.push(width(f))
      if (f.status.sel === 'string') expect(ed.selText(5)).toBe('"read: {e}"')
    }
    expect(seen).toContain('string')
    expect(seen).toContain('macro call')
    expect(ed.selText(5)).toBe('anyhow!("read: {e}")')
    for (let i = 1; i < widths.length; i++) expect(widths[i]).toBeGreaterThanOrEqual(widths[i - 1])
    const before = width(ed.frame)
    await ed.cmd('shrink_selection')
    expect(width(ed.frame)).toBeLessThan(before)
    expect(ed.frame.status.sel).toBe(seen[seen.length - 2])
  })

  test('expanding far enough reaches the whole line/statement', async ({ ed }) => {
    const p = scratch('expand2.rs', readDisk('alpha/src/main.rs'))
    await ed.open(p)
    await ed.tap(3, 8) // inside `path` in `let path = "notes.md";`
    let last = ''
    for (let i = 0; i < 4; i++) last = (await ed.cmd('expand_selection')).status.sel
    expect(last).not.toBe('')
    expect(ed.selText(3).trim().length).toBeGreaterThan(4)
  })

  test('select_next_sibling / prev move along siblings', async ({ ed }) => {
    const p = scratch('sib.rs', 'fn f() { let v = [10, 20, 30]; }\n')
    await ed.open(p)
    const t = ed.line(0)!.text
    await ed.tap(0, t.indexOf('20'))
    for (let i = 0; i < 4 && ed.selText(0) !== '20'; i++) await ed.cmd('expand_selection')
    expect(ed.selText(0)).toBe('20')
    // helix-core walks all siblings, punctuation included: 20 -> "," -> 30
    await ed.cmd('select_next_sibling')
    expect(ed.selText(0)).toBe(',')
    await ed.cmd('select_next_sibling')
    expect(ed.selText(0)).toBe('30')
    await ed.cmd('select_prev_sibling')
    await ed.cmd('select_prev_sibling')
    expect(ed.selText(0)).toBe('20')
  })
})

test.describe('editing', () => {
  test('i, type, Esc, :w', async ({ ed }) => {
    const p = scratch('ins.txt', T)
    await ed.open(p)
    expect((await ed.cmd('insert_mode')).mode).toBe('insert')
    const f = await ed.input('XY')
    expect(f.ack).toBe(ed.seq)
    expect(ed.line(0)!.text).toBe('XYone two three')
    expect(f.doc.modified).toBe(true)
    expect(ed.primary).toMatchObject({ l: 0, c: 2 })
    expect((await ed.cmd('normal_mode')).mode).toBe('normal')
    await ed.command('w')
    expect(readDisk(p)).toBe('XY' + T)
    expect(ed.frame.doc.modified).toBe(false)
  })

  test('a, I, A', async ({ ed }) => {
    const p = scratch('aIA.txt', T)
    await ed.open(p)
    await ed.cmd('append_mode'); await ed.input('1'); await ed.cmd('normal_mode')
    expect(ed.line(0)!.text).toBe('o1ne two three')
    await ed.tap(2, 8)
    await ed.cmd('insert_at_line_start'); await ed.input('2'); await ed.cmd('normal_mode')
    expect(ed.line(2)!.text).toBe('    2six seven')
    await ed.tap(1, 0)
    await ed.cmd('insert_at_line_end'); await ed.input('3'); await ed.cmd('normal_mode')
    expect(ed.line(1)!.text).toBe('four five3')
  })

  test('o and O open lines', async ({ ed }) => {
    const p = scratch('oO.txt', T)
    await ed.open(p)
    await ed.cmd('open_below')
    expect(ed.frame.mode).toBe('insert')
    expect(ed.primary).toMatchObject({ l: 1, c: 0 })
    await ed.input('below'); await ed.cmd('normal_mode')
    await ed.tap(0, 0)
    await ed.cmd('open_above'); await ed.input('above'); await ed.cmd('normal_mode')
    await ed.command('w')
    expect(readDisk(p)).toBe('above\none two three\nbelow\nfour five\n    six seven\n')
  })

  test('o keeps indentation in rust', async ({ ed }) => {
    const p = scratch('indent.rs', 'fn main() {\n    let a = 1;\n}\n')
    await ed.open(p)
    await ed.tap(1, 6)
    await ed.cmd('open_below')
    expect(ed.primary).toMatchObject({ l: 2, c: 4 })
    await ed.input('let b = 2;'); await ed.cmd('normal_mode')
    expect(ed.line(2)!.text).toBe('    let b = 2;')
  })

  test('insert-mode keys: Backspace Delete Enter Tab arrows Home End', async ({ ed }) => {
    const p = scratch('keys.txt', 'abcdef\n')
    await ed.open(p)
    await ed.tap(0, 3)
    await ed.cmd('insert_mode')
    await ed.key('Backspace'); expect(ed.line(0)!.text).toBe('abdef')
    await ed.key('Delete'); expect(ed.line(0)!.text).toBe('abef')
    await ed.key('Left'); await ed.key('Right'); await ed.key('Right')
    expect(ed.primary.c).toBe(3)
    await ed.key('Home'); expect(ed.primary.c).toBe(0)
    await ed.key('End'); expect(ed.primary.c).toBe(4)
    await ed.key('Enter')
    expect(ed.primary).toMatchObject({ l: 1, c: 0 })
    await ed.key('Up'); expect(ed.primary.l).toBe(0)
    await ed.key('Down'); expect(ed.primary.l).toBe(1)
    await ed.key('Tab')
    expect(ed.line(1)!.text).toMatch(/^(\t| {2,8})$/)
    expect(ed.frame.ack).toBe(ed.seq)
    await ed.cmd('normal_mode'); await ed.command('w')
    expect(readDisk(p)).toMatch(/^abef\n(\t| {2,8})\n$/)
  })

  test('c on w replaces the word', async ({ ed }) => {
    const p = scratch('c.txt', T)
    await ed.open(p)
    await ed.cmd('move_next_word_start')
    const f = await ed.cmd('change_selection')
    expect(f.mode).toBe('insert')
    expect(ed.line(0)!.text).toBe('two three')
    await ed.input('ONE '); await ed.cmd('normal_mode')
    expect(ed.line(0)!.text).toBe('ONE two three')
  })

  test('x d, undo, redo', async ({ ed }) => {
    const p = scratch('d.txt', T)
    await ed.open(p)
    const n = ed.frame.doc.lines
    await ed.cmds('extend_line_below', 'delete_selection')
    expect(ed.line(0)!.text).toBe('four five')
    expect(ed.frame.doc.lines).toBe(n - 1)
    await ed.cmd('undo')
    expect(ed.line(0)!.text).toBe('one two three')
    expect(ed.frame.doc.lines).toBe(n)
    await ed.cmd('redo')
    expect(ed.line(0)!.text).toBe('four five')
  })

  test('undo reverts a whole insert session', async ({ ed }) => {
    const p = scratch('undo-ins.txt', T)
    await ed.open(p)
    await ed.cmd('insert_mode')
    for (const ch of 'hello') await ed.input(ch)
    await ed.cmd('normal_mode')
    await ed.cmd('undo')
    expect(ed.line(0)!.text).toBe('one two three')
    expect(ed.frame.doc.modified).toBe(false)
  })

  test('x y p duplicates a line; d then P restores it', async ({ ed }) => {
    const p = scratch('yp.txt', T)
    await ed.open(p)
    await ed.cmds('extend_line_below', 'yank', 'paste_after')
    expect(ed.frame.lines.slice(0, 3).map((l) => l.text)).toEqual(['one two three', 'one two three', 'four five'])
    await ed.tap(2, 0)
    await ed.cmds('extend_line_below', 'delete_selection')
    await ed.tap(0, 0)
    await ed.cmd('paste_before')
    expect(ed.frame.lines.slice(0, 3).map((l) => l.text)).toEqual(['four five', 'one two three', 'one two three'])
  })

  test('yank does not change the document', async ({ ed }) => {
    await ed.open(scratch('y.txt', T))
    await ed.cmds('move_next_word_start', 'yank')
    expect(ed.frame.doc.modified).toBe(false)
  })

  test('indent and unindent', async ({ ed }) => {
    await ed.open(scratch('ind.rs', 'fn a() {}\n'))
    await ed.cmd('indent')
    expect(ed.line(0)!.text).toBe('    fn a() {}')
    await ed.cmd('unindent')
    expect(ed.line(0)!.text).toBe('fn a() {}')
  })

  test('toggle_comments in rust', async ({ ed }) => {
    await ed.open(scratch('cmt.rs', 'fn a() {\n    let x = 1;\n}\n'))
    await ed.tap(1, 6)
    await ed.cmd('toggle_comments')
    expect(ed.line(1)!.text).toBe('    // let x = 1;')
    await ed.cmd('toggle_comments')
    expect(ed.line(1)!.text).toBe('    let x = 1;')
  })
})

test.describe('search', () => {
  const S = 'alpha beta alpha gamma\nalpha\n'

  test('search selects the match and n/N cycle through all of them', async ({ ed }) => {
    await ed.open(scratch('search.txt', S))
    await ed.search('gamma')
    expect(ed.selText(0)).toBe('gamma')
    expect(ed.primary.l).toBe(0)
    await ed.search('alpha')
    const at = () => `${ed.primary.l}:${ed.frame.sels.find((s) => s.l === ed.primary.l)!.from}`
    const seen = new Set([at()])
    for (let i = 0; i < 3; i++) { await ed.cmd('search_next'); seen.add(at()); expect(ed.selText()).toBe('alpha') }
    expect(seen).toEqual(new Set(['0:0', '0:11', '1:0']))
    const here = at()
    await ed.cmd('search_next'); await ed.cmd('search_prev')
    expect(at()).toBe(here)
  })

  test('backwards search', async ({ ed }) => {
    await ed.open(scratch('searchb.txt', S))
    await ed.cmd('goto_last_line')
    await ed.search('beta', true)
    expect(ed.primary.l).toBe(0)
    expect(ed.selText(0)).toBe('beta')
  })

  test('regex search', async ({ ed }) => {
    await ed.open(scratch('searchre.txt', 'id_1 id_22 id_333\n'))
    await ed.search('id_\\d{3}')
    expect(ed.selText(0)).toBe('id_333')
  })

  test('* searches for the selection', async ({ ed }) => {
    await ed.open(scratch('star.txt', S))
    await ed.tap(0, 12)
    await ed.cmd('select_textobject_inner:w')
    expect(ed.selText(0)).toBe('alpha')
    await ed.cmd('search_selection')
    await ed.cmd('search_next')
    expect(ed.selText()).toBe('alpha')
    expect(`${ed.primary.l}`).toBe('1')
  })

  test('a bad regex is a warning, not a crash', async ({ ed }) => {
    await ed.open(scratch('badre.txt', S))
    const mark = ed.log.length
    await ed.search('(unclosed')
    expect(ed.msgsSince(mark).some((m) => m.level !== 'info' && /regex/i.test(m.text))).toBe(true)
    expect(ed.ws.readyState).toBe(1)
  })

  test('no match leaves the selection alone and says so', async ({ ed }) => {
    await ed.open(scratch('nomatch.txt', S))
    await ed.tap(1, 2)
    const mark = ed.log.length
    await ed.search('zebra')
    expect(ed.primary).toMatchObject({ l: 1, c: 2 })
    expect(ed.msgsSince(mark).length + (ed.frame.status.msg ? 1 : 0)).toBeGreaterThan(0)
  })
})

test.describe('phone clipboard', () => {
  test('register reply carries the yank; set_register feeds paste', async ({ ed }) => {
    await ed.open(scratch('clip.txt', T))
    await ed.cmd('move_next_word_end')
    await ed.cmd('yank')
    const r = await ed.sendUntil<{ t: 'register'; text: string }>({ t: 'register' }, (m) => m.t === 'register')
    expect(r.text).toBe('one')
    await ed.send({ t: 'set_register', text: 'XY' })
    await ed.cmd('collapse_selection')
    await ed.cmd('goto_line_start')
    const f = await ed.cmd('paste_before')
    expect(f.lines[0].text).toBe('XYone two three')
  })
})
