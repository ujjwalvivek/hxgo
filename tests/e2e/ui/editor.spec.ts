// Drawing frames, the pad, tapping in code, insert mode and optimistic typing, reconnects.
import { BASE, readDisk, scratch } from '../lib/env'
import { expect, keyboardDown, lineText, show, tapChar, test } from '../lib/ui'

const T = 'one two three\nfour five\n    six seven\n'

test('draws the server frame: line numbers, text, mode, position', async ({ page, app, ed }) => {
  await show(ed, app, scratch('draw.txt', T))
  expect(await lineText(page, 0)).toBe('one two three')
  expect(await lineText(page, 2)).toBe('    six seven')
  await expect(app.status.mode).toHaveText(/NOR/)
  await expect(app.status.pos).toHaveText('1:1')
  await expect(app.cursor.first()).toBeVisible()
})

test('pad keys run the matching helix commands', async ({ app, ed }) => {
  await show(ed, app, scratch('padkeys.txt', T))
  const steps: [string, string][] = [
    ['move_next_word_start', '1:4'], ['move_line_down', '2:4'], ['move_char_right', '2:5'],
    ['move_char_left', '2:4'], ['move_line_up', '1:4'], ['goto_last_line', '3:1'],
    ['goto_file_start', '1:1'], ['move_prev_word_start', '1:1'],
  ]
  for (const [cmd, pos] of steps) {
    await app.key(cmd).tap()
    await expect(app.status.pos, cmd).toHaveText(pos)
  }
})

test('x and % paint selections; ⌥o grows with a syntax name', async ({ page, app, ed }) => {
  await show(ed, app, scratch('padsel.rs', 'fn main() {\n    let s = "hi";\n}\n'))
  await app.key('extend_line_below').tap()
  await expect(app.selection.first()).toBeVisible()
  await expect(app.status.sel).toContainText('line')
  await tapChar(page, 1, 13)
  await expect(app.status.pos).toHaveText('2:14')
  for (let i = 0; i < 3; i++) await app.key('expand_selection').tap()
  await expect(app.status.sel).not.toHaveText('')
  await app.key('select_all').tap()
  expect(await app.selection.count()).toBeGreaterThanOrEqual(3)
})

test('tapping a character moves the cursor there', async ({ page, app, ed }) => {
  await show(ed, app, scratch('tapchar.txt', T))
  await tapChar(page, 1, 5)
  await expect(app.status.pos).toHaveText('2:6')
  expect(ed.primary).toMatchObject({ l: 1, c: 5 })
  expect(await keyboardDown(page)).toBe(true)
})

test('tapping past the end of a line puts the cursor at its end', async ({ page, app, ed }) => {
  await show(ed, app, scratch('tapend.txt', 'ab\nlonger line\n'))
  const b = (await app.line(0).boundingBox())!
  await page.touchscreen.tap(b.x + b.width - 4, b.y + b.height / 2)
  await expect(app.status.pos).toHaveText(/^1:(2|3)$/)
})

test('i opens insert mode: key row replaces the pad and the input has focus', async ({ page, app, ed }) => {
  await show(ed, app, scratch('insmode.txt', T))
  await app.key('insert_mode').tap()
  await expect(app.status.mode).toHaveText(/INS/)
  await expect(app.keyrow).toBeVisible()
  await expect(app.pad).toBeHidden()
  await expect(app.input).toBeFocused()
  for (const k of ['Esc', 'Tab', 'Left', 'Right', '(', '[', '{', ';', '"']) await expect(app.rowKey(k), k).toBeVisible()
  await app.rowKey('Esc').tap()
  await expect(app.status.mode).toHaveText(/NOR/)
  await expect(app.pad).toBeVisible()
  expect(await keyboardDown(page)).toBe(true)
})

test('typing reaches the server and :w saves it', async ({ page, app, ed }) => {
  const p = scratch('typing.txt', T)
  await show(ed, app, p)
  await app.key('insert_mode').tap()
  await page.keyboard.type('hey ')
  await expect.poll(() => lineText(page, 0)).toBe('hey one two three')
  await app.rowKey('Esc').tap()
  await app.key('save').tap()
  await expect.poll(() => readDisk(p)).toBe('hey ' + T)
  await expect(app.docModified).toBeHidden()
})

test('Enter and Backspace from the native keyboard', async ({ page, app, ed }) => {
  const p = scratch('enterbs.txt', 'ab\n')
  await show(ed, app, p)
  await tapChar(page, 0, 1)
  await app.key('insert_mode').tap()
  await page.keyboard.press('Enter')
  await page.keyboard.type('xy')
  await page.keyboard.press('Backspace')
  await expect.poll(() => lineText(page, 1)).toBe('xb')
  expect(await lineText(page, 0)).toBe('a')
})

test('key row inserts brackets and moves the cursor', async ({ page, app, ed }) => {
  await show(ed, app, scratch('keyrow.txt', '\n'))
  await app.key('insert_mode').tap()
  await app.rowKey('(').tap()
  await app.rowKey(';').tap()
  await app.rowKey('Left').tap()
  await page.keyboard.type('x')
  await expect.poll(() => lineText(page, 0)).toMatch(/^\(x;|^\(x\);?$|^\(x\)?;$/)
  await expect(app.input).toBeFocused()
})

test('typing is drawn before the server answers (optimistic echo)', async ({ page, ed }) => {
  // Delay every server->client message on /ws/edit by 600 ms, like a slow tailnet.
  await page.routeWebSocket(/\/ws\/edit/, (ws) => {
    const server = ws.connectToServer()
    server.onMessage((m) => setTimeout(() => ws.send(m), 600))
  })
  const { sel } = await import('../lib/sel')
  const app = sel(page)
  await ed.open(scratch('optimistic.txt', 'abc\n'))
  await page.goto(BASE() + '/')
  await expect(app.docName).toHaveText(/optimistic\.txt/, { timeout: 10_000 })
  await app.key('insert_mode').tap()
  await expect(app.status.mode).toHaveText(/INS/)
  await page.keyboard.type('Z')
  // well under the 600 ms the server reply takes
  await expect.poll(() => lineText(page, 0), { timeout: 250, intervals: [20] }).toBe('Zabc')
  // and it stays right once the server catches up
  await page.waitForTimeout(900)
  expect(await lineText(page, 0)).toBe('Zabc')
})

test('fast typing on a slow link ends with exactly what was typed', async ({ page, ed }) => {
  await page.routeWebSocket(/\/ws\/edit/, (ws) => {
    const server = ws.connectToServer()
    server.onMessage((m) => setTimeout(() => ws.send(m), 150 + Math.random() * 200))
  })
  const { sel } = await import('../lib/sel')
  const app = sel(page)
  const p = scratch('slowfast.txt', '\n')
  await ed.open(p)
  await page.goto(BASE() + '/')
  await expect(app.docName).toHaveText(/slowfast\.txt/, { timeout: 10_000 })
  await app.key('insert_mode').tap()
  const words = 'the quick brown fox jumps'
  await page.keyboard.type(words, { delay: 15 })
  await page.waitForTimeout(1200)
  expect(await lineText(page, 0)).toBe(words)
  await ed.sync()
  expect(ed.line(0)!.text).toBe(words)
})

test('long lines wrap instead of scrolling sideways', async ({ page, app, ed }) => {
  await show(ed, app, scratch('wrap.txt', 'x'.repeat(400) + '\nnext\n'))
  const b0 = (await app.line(0).boundingBox())!
  const b1 = (await app.line(1).boundingBox())!
  expect(b0.height).toBeGreaterThan(b1.height * 2)
  const { sw, iw } = await page.evaluate(() => ({ sw: document.documentElement.scrollWidth, iw: innerWidth }))
  expect(sw).toBeLessThanOrEqual(iw)
})

test('git diff bars in the gutter', async ({ app, ed }) => {
  await show(ed, app, 'alpha/src/main.rs')
  await expect(app.gutterDiff(3)).toHaveAttribute('data-kind', 'mod')
  await expect(app.gutterDiff(8)).toHaveAttribute('data-kind', 'add')
})

test(': command line runs typed commands', async ({ page, app, ed }) => {
  await show(ed, app, scratch('cmdline.txt', T))
  await app.key('command').tap()
  await expect(app.cmdline).toBeFocused()
  await page.keyboard.type('3')
  await page.keyboard.press('Enter')
  await expect(app.status.pos).toHaveText(/^3:/)
  await expect(app.cmdline).toBeHidden()
})

test('/ searches and n repeats', async ({ page, app, ed }) => {
  await show(ed, app, scratch('search-ui.txt', 'five\nfour five\nfive\n'))
  await app.key('search').tap()
  await expect(app.searchline).toBeFocused()
  await page.keyboard.type('five')
  await page.keyboard.press('Enter')
  await expect(app.status.pos).toHaveText(/^2:/)
  await app.key('search_next').tap()
  await expect(app.status.pos).toHaveText(/^3:/)
})

test('errors from the server are shown in the status line', async ({ app, ed }) => {
  await show(ed, app, 'alpha/src/lib.rs')
  await app.key('goto_definition').tap()
  await expect(app.status.msg).toContainText(/LSP/i)
})

test('reload (phone slept) restores the same file and cursor', async ({ page, app, ed }) => {
  await show(ed, app, scratch('sleep.txt', T))
  await tapChar(page, 2, 6)
  await expect(app.status.pos).toHaveText('3:7')
  await page.reload()
  await expect(app.conn).toHaveAttribute('data-state', 'open', { timeout: 10_000 })
  await expect(app.docName).toHaveText(/sleep\.txt/)
  await expect(app.status.pos).toHaveText('3:7')
})

test('a dropped socket reconnects by itself', async ({ page, ed }) => {
  let n = 0
  const conns: { close: () => Promise<void> }[] = []
  await page.routeWebSocket(/\/ws\/edit/, (ws) => { n++; ws.connectToServer(); conns.push(ws) })
  const { sel } = await import('../lib/sel')
  const app = sel(page)
  await ed.open(scratch('drop.txt', T))
  await page.goto(BASE() + '/')
  await expect(app.conn).toHaveAttribute('data-state', 'open', { timeout: 10_000 })
  await conns[0].close()
  await expect(app.conn).toHaveAttribute('data-state', 'closed', { timeout: 3000 })
  await expect(app.conn).toHaveAttribute('data-state', 'open', { timeout: 15_000 })
  expect(n).toBeGreaterThanOrEqual(2)
  await app.key('move_line_down').tap()
  await expect(app.status.pos).toHaveText(/^2:/)
})
