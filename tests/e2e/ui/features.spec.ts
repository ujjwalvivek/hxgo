// Swipe between buffers, haptics toggle, switcher commands, LSP indicator, file-tree alignment, git pull.
import type { Page } from '@playwright/test'
import { hfetch, readDisk, scratch } from '../lib/env'
import { expect, show, test } from '../lib/ui'

/** Horizontal swipe on the code area (touchstart/touchend, like a thumb). WebKit has no Touch
 *  constructor, so the events are plain Events carrying touch lists with the fields the app reads. */
async function swipe(page: Page, dx: number) {
  await page.getByTestId('editor').evaluate((el, dx) => {
    const r = el.getBoundingClientRect()
    const x = r.left + r.width / 2 - dx / 2, y = r.top + r.height / 2
    const t = (cx: number) => ({ identifier: 1, target: el, clientX: cx, clientY: y, pageX: cx, pageY: y, screenX: cx, screenY: y })
    const fire = (type: string, touches: object[], changed: object[]) => {
      const e = new Event(type, { bubbles: true, cancelable: true })
      Object.defineProperty(e, 'touches', { value: touches })
      Object.defineProperty(e, 'changedTouches', { value: changed })
      el.dispatchEvent(e)
    }
    fire('touchstart', [t(x)], [t(x)])
    fire('touchend', [], [t(x + dx)])
  }, dx)
}

async function runCommand(page: Page, app: any, name: string) {
  await app.key('space').tap()
  await expect(app.switcher.panel).toBeVisible()
  await page.keyboard.type(name)
  await expect(app.switcher.item('command').first()).toContainText(name)
  await page.keyboard.press('Enter')
  await expect(app.switcher.panel).toBeHidden()
}

test('swiping the code left/right cycles buffers', async ({ page, app, ed }) => {
  const a = scratch('swipe-a.txt', 'a\n'), b = scratch('swipe-b.txt', 'b\n')
  await ed.open(a)
  await show(ed, app, b)
  await swipe(page, -150)
  await expect(app.docName).not.toHaveText(/swipe-b\.txt$/)
  await swipe(page, 150)
  await expect(app.docName).toHaveText(/swipe-b\.txt$/)
  // a short or vertical-ish drag is not a swipe
  await swipe(page, -30)
  await expect(app.docName).toHaveText(/swipe-b\.txt$/)
})

test('haptics toggle from the switcher, saved in server-side UI state', async ({ page, app }) => {
  const state = async () => (await (await hfetch('/api/state')).json()).haptics
  await runCommand(page, app, 'toggle haptics')
  await expect(app.status.msg).toContainText('haptics off')
  await expect.poll(state).toBe(false)
  await runCommand(page, app, 'toggle haptics')
  await expect(app.status.msg).toContainText('haptics on')
  await expect.poll(state).toBe(true)
})

test('switcher commands run editor actions (save, next buffer)', async ({ page, app, ed }) => {
  const p = scratch('swcmd.txt', 'one\n')
  // "next buffer" needs a second buffer, even when this test runs on its own
  await ed.open(scratch('swcmd-other.txt', 'other\n'))
  await show(ed, app, p)
  await ed.cmd('insert_mode'); await ed.input('X'); await ed.cmd('normal_mode')
  await runCommand(page, app, 'save')
  await expect.poll(() => readDisk(p)).toBe('Xone\n')
  await runCommand(page, app, 'next buffer')
  await expect(app.docName).not.toHaveText(/swcmd\.txt$/)
})

test('LSP indicator shows a state and opens its detail', async ({ app, ed }) => {
  await show(ed, app, 'alpha/src/lib.rs')
  await expect(app.lsp).toBeVisible()
  expect(['ready', 'starting', 'error', 'none', 'unknown', 'stopped']).toContain(await app.lsp.getAttribute('data-state'))
  await app.lsp.tap()
  await expect(app.lspDetail).toBeVisible()
  await app.lspDetail.tap()
  await expect(app.lspDetail).toBeHidden()
})

test('file tree: files and folders at one depth start at the same x', async ({ page, app }) => {
  await app.key('files').tap()
  // the tree loads and may auto-expand alpha: only tap it open once it is there and still closed
  await expect(app.files.item('alpha')).toBeVisible()
  await expect(async () => {
    if (!(await app.files.item('alpha/Cargo.toml').isVisible())) await app.files.item('alpha').tap()
    await expect(app.files.item('alpha/Cargo.toml')).toBeVisible({ timeout: 1000 })
  }).toPass({ timeout: 8000 })
  const textLeft = (path: string, name: string) => page.locator(`[data-testid="tree-item"][data-path="${path}"]`).evaluate((el, name) => {
    const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    for (let n = w.nextNode(); n; n = w.nextNode()) {
      const i = n.textContent!.indexOf(name)
      if (i >= 0) { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 1); return r.getBoundingClientRect().left }
    }
    return NaN
  }, name)
  // measure once the panel has finished sliding in and the tree has settled
  await expect.poll(async () => {
    const folder = await textLeft('alpha/src', 'src')
    const file = await textLeft('alpha/Cargo.toml', 'Cargo.toml')
    return folder >= 0 ? Math.abs(folder - file) : Infinity
  }, { message: 'folder and file text start at the same x' }).toBeLessThanOrEqual(1)
})

test('git panel shows pull alongside fetch and push', async ({ app, ed }) => {
  await show(ed, app, 'gamma/a.txt')
  await app.key('files').tap()
  await app.files.tabGit.tap()
  for (const b of [app.git.fetch, app.git.pull, app.git.push]) await expect(b).toBeVisible()
})
