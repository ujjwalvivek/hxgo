import type { Page } from '@playwright/test'
import { Edit } from './edit'
import { BASE, hfetch } from './env'
import { sel } from './sel'
import { expect, test as base } from './test'

export { expect }

/**
 * `app`: the PWA loaded at phone size and connected. `ed` (from lib/test) is a protocol client on the
 * same process-global editor, so tests can set up state fast (open a file) and then drive it by touch.
 */
export const test = base.extend<{ app: ReturnType<typeof sel> }>({
  app: async ({ page }, use) => {
    // UI state persists server-side: start every test from a clean slate
    await hfetch('/api/state', { method: 'PUT', headers: { 'content-type': 'application/json' }, body: '{}' })
    const s = await openApp(page)
    await expect(s.editor).toBeVisible()
    await use(s)
  },
})

/**
 * Load the PWA and make sure this page holds hxgo. Every test runs in a fresh browser context (new
 * client id) and the previous test's page keeps the slot for 30 s, so a plain goto lands on the
 * connected-elsewhere wall: take over from it.
 */
export async function openApp(page: Page) {
  await page.goto(BASE() + '/')
  const s = sel(page)
  // one device at a time: if the previous test's page still holds the slot, take it over
  if (await s.elsewhere.isVisible({ timeout: 1500 }).catch(() => false)) await s.takeOver.tap()
  await expect(s.conn).toHaveAttribute('data-state', 'open', { timeout: 10_000 })
  return s
}

/** Open a file through the protocol and wait for the UI to show it. */
export async function show(ed: Edit, app: ReturnType<typeof sel>, wire: string) {
  await ed.open(wire)
  // doc-name may show the path inside the project ("src/main.rs"); it must end with the file name
  await expect(app.docName).toHaveText(new RegExp(`(^|/)${esc(wire.split('/').pop()!)}$`))
}

/** Text of one rendered line, as the user sees it (gutter excluded). */
export async function lineText(page: Page, n: number) {
  return page.locator(`[data-testid="line"][data-n="${n}"] [data-testid="line-text"]`).innerText()
}

/** Tap on the character at UTF-16 column `col` of doc line `n`. */
export async function tapChar(page: Page, n: number, col: number) {
  const box = await page.evaluate(([n, col]) => {
    const el = document.querySelector(`[data-testid="line"][data-n="${n}"] [data-testid="line-text"]`)
    if (!el) return null
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
    let left = col
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const len = node.textContent!.length
      if (left < len) {
        const r = document.createRange()
        r.setStart(node, left); r.setEnd(node, left + 1)
        const b = r.getBoundingClientRect()
        return { x: b.left + b.width / 2, y: b.top + b.height / 2 }
      }
      left -= len
    }
    return null
  }, [n, col] as const)
  if (!box) throw new Error(`no char ${n}:${col} on screen`)
  await page.touchscreen.tap(box.x, box.y)
}

/** Nothing editable has focus, so the iOS keyboard would be down. */
export async function keyboardDown(page: Page) {
  return page.evaluate(() => {
    const a = document.activeElement
    return !a || a === document.body || !(a instanceof HTMLInputElement || a instanceof HTMLTextAreaElement || (a as HTMLElement).isContentEditable)
  })
}

const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** The pad can't be tapped: hidden, or covered by a panel/scrim at its center. */
export async function padBlocked(page: Page) {
  return page.evaluate(() => {
    const pad = document.querySelector('[data-testid="pad"]') as HTMLElement | null
    if (!pad || pad.offsetParent === null) return true
    const r = pad.getBoundingClientRect()
    if (r.width === 0 || r.height === 0) return true
    for (const [fx, fy] of [[0.25, 0.5], [0.5, 0.5], [0.75, 0.5]]) {
      const el = document.elementFromPoint(r.left + r.width * fx, r.top + r.height * fy)
      if (el && pad.contains(el)) return false
    }
    return true
  })
}
