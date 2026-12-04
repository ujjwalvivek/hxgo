// Single device, phone-only gate, quick switcher, pending-edits indicator.
import { BASE, scratch } from '../lib/env'
import { sel } from '../lib/sel'
import { expect, lineText, openApp, show, test } from '../lib/ui'

test('a second phone gets the connected-elsewhere wall and can take over', async ({ page, app, browser }, info) => {
  const other = await browser.newContext({ ...info.project.use })
  const p2 = await other.newPage()
  try {
    await p2.goto(BASE() + '/')
    const b = sel(p2)
    await expect(b.elsewhere).toBeVisible({ timeout: 10_000 })
    await expect(b.elsewhere).toHaveAttribute('data-state', 'busy')
    await b.takeOver.tap()
    await expect(b.conn).toHaveAttribute('data-state', 'open', { timeout: 10_000 })
    await expect(b.elsewhere).toBeHidden()
    await expect(app.elsewhere).toBeVisible({ timeout: 10_000 })
    await expect(app.elsewhere).toHaveAttribute('data-state', 'evicted')
    // and back
    await app.takeOver.tap()
    await expect(app.conn).toHaveAttribute('data-state', 'open', { timeout: 10_000 })
  } finally { await other.close() }
  void page
})

test('a desktop-size, non-touch browser gets the phone-only screen', async ({ browser }) => {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, hasTouch: false, isMobile: false })
  const p = await ctx.newPage()
  try {
    await p.goto(BASE() + '/')
    await expect(p.getByTestId('phone-only')).toBeVisible({ timeout: 10_000 })
    await expect(p.getByTestId('pad')).toHaveCount(0)
    await p.goto(BASE() + '/?anysize')
    await expect(p.getByTestId('pad')).toBeVisible({ timeout: 10_000 })
  } finally { await ctx.close() }
})

test('space opens the quick switcher; typing filters and Enter opens', async ({ page, app, ed }) => {
  await show(ed, app, scratch('switch.txt', 'x\n'))
  await app.key('space').tap()
  await expect(app.switcher.panel).toBeVisible()
  await page.keyboard.type('lib.rs')
  // Enter opens the first item: wait for the search to put lib.rs there (a buffer if an earlier
  // test left it open, else a file), not just for the idle list to show it somewhere
  await expect(app.switcher.item().first()).toContainText('lib.rs')
  await page.keyboard.press('Enter')
  await expect(app.switcher.panel).toBeHidden()
  await expect(app.docName).toHaveText(/(^|\/)lib\.rs$/)
})

test('switcher lists open buffers and commands', async ({ page, app, ed }) => {
  const p = scratch('switchbuf.txt', 'x\n')
  await ed.open(p)
  await show(ed, app, 'alpha/src/lib.rs')
  await app.key('space').tap()
  await page.keyboard.type('switchbuf')
  await expect(app.switcher.item('buffer').first()).toContainText('switchbuf.txt')
  await page.keyboard.press('Enter')
  await expect(app.docName).toHaveText(/switchbuf\.txt$/)
  await app.key('space').tap()
  await page.keyboard.type('key grid')
  await expect(app.switcher.item('command').first()).toBeVisible()
})

test('pending indicator shows when edits wait long for an ack, then clears', async ({ page, ed }) => {
  let delay = 0
  await page.routeWebSocket(/\/ws\/edit/, (ws) => {
    const server = ws.connectToServer()
    server.onMessage((m) => setTimeout(() => ws.send(m), delay))
  })
  await ed.open(scratch('pending.txt', '\n'))
  const app = await openApp(page)
  await expect(app.docName).toHaveText(/pending\.txt$/, { timeout: 10_000 })
  await app.key('insert_mode').tap()
  await expect(app.status.mode).toHaveText(/INS/)
  delay = 2500
  await page.keyboard.type('slow')
  await expect(app.pending).toBeVisible({ timeout: 2400 })
  await expect(app.pending).toBeHidden({ timeout: 5000 })
  expect(await lineText(page, 0)).toBe('slow')
})
