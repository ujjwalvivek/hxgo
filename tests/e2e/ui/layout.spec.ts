// Phone layout rules from CLAUDE.md: no zoom traps, no contenteditable, thumb-sized pad, keyboard stays down.
import { PAD } from '../lib/sel'
import { scratch } from '../lib/env'
import { expect, keyboardDown, show, test } from '../lib/ui'

test('fits the screen: no horizontal scroll, nothing off-screen', async ({ page, app }) => {
  const { sw, iw } = await page.evaluate(() => ({ sw: document.documentElement.scrollWidth, iw: innerWidth }))
  expect(sw).toBeLessThanOrEqual(iw)
  await expect(app.pad).toBeInViewport({ ratio: 1 })
  await expect(app.status.mode).toBeInViewport({ ratio: 1 })
})

test('no contenteditable anywhere; hidden input is 16px so iOS does not zoom', async ({ page, app }) => {
  expect(await page.locator('[contenteditable]:not([contenteditable="false"])').count()).toBe(0)
  const fs = await app.input.evaluate((el) => parseFloat(getComputedStyle(el).fontSize))
  expect(fs).toBeGreaterThanOrEqual(16)
  expect(await app.input.evaluate((el) => el.tagName)).toBe('TEXTAREA')
  expect(await app.input.evaluate((el) => getComputedStyle(el).position)).toBe('fixed')
  const viewport = await page.locator('meta[name="viewport"]').getAttribute('content')
  expect(viewport).toContain('width=device-width')
})

test('every pad key is present, inside the screen, and thumb-sized', async ({ app }) => {
  // dense layout (user's call): grid keys >= 36x36, top row >= 30 tall
  const top = new Set<string>(PAD.top.map(([, c]) => c))
  for (const [label, cmd] of [...PAD.top, ...PAD.move, ...PAD.act]) {
    const k = app.key(cmd)
    await expect(k, `${label} (${cmd})`).toBeVisible()
    // 0.99: fractional viewport sizes leave a sub-pixel sliver outside on some phones
    await expect(k, `${label} in viewport`).toBeInViewport({ ratio: 0.99 })
    const b = (await k.boundingBox())!
    expect(b.height, `${label} height`).toBeGreaterThanOrEqual(top.has(cmd) ? 30 : 36)
    expect(b.width, `${label} width`).toBeGreaterThanOrEqual(36)
  }
})

test('pad sits below the code and the status line, not on top of them', async ({ app }) => {
  const pad = (await app.pad.boundingBox())!
  const st = (await app.status.mode.boundingBox())!
  const ed = (await app.editor.boundingBox())!
  expect(st.y + st.height).toBeLessThanOrEqual(pad.y + 1)
  expect(ed.y).toBeLessThan(pad.y)
})

test('tapping pad keys never focuses an input (keyboard stays down)', async ({ page, app, ed }) => {
  await show(ed, app, scratch('kbd.txt', 'one two three\nfour five\n'))
  for (const cmd of ['move_next_word_start', 'move_line_down', 'extend_line_below', 'expand_selection', 'goto_file_start', 'yank', 'files']) {
    await app.key(cmd).tap()
    expect(await keyboardDown(page), `after ${cmd}`).toBe(true)
    if (cmd === 'files') await app.files.close.tap()
  }
})

test('theme: paper palette and JetBrains Mono', async ({ page, app }) => {
  // paper, the default theme (web/src/app.css): bg #f8f1e3
  const bg = await page.evaluate(() => getComputedStyle(document.body).backgroundColor)
  expect(bg).toBe('rgb(248, 241, 227)')
  const font = await app.editor.evaluate((el) => getComputedStyle(el).fontFamily)
  expect(font).toMatch(/hx mono|JetBrains/i)
  await document_fonts_ready(page)
  const fam = font.split(',')[0].trim()
  expect(await page.evaluate((f) => document.fonts.check(`12px ${f}`), fam), `${fam} loaded`).toBe(true)
})

test('screenshot for visual review', async ({ page, app, ed }, info) => {
  await show(ed, app, 'alpha/src/main.rs')
  await page.waitForTimeout(300)
  await info.attach(`${info.project.name}.png`, { body: await page.screenshot(), contentType: 'image/png' })
})

async function document_fonts_ready(page: import('@playwright/test').Page) {
  await page.evaluate(() => document.fonts.ready.then(() => undefined))
}

test('a bottom band sits under every view; keys and panels stop above it', async ({ page, app }) => {
  const foot = page.getByTestId('foot')
  const vp = page.viewportSize()!
  const fb = (await foot.boundingBox())!
  expect(fb.y + fb.height).toBeGreaterThanOrEqual(vp.height - 1)
  expect(fb.height).toBeGreaterThanOrEqual(20)
  // panels slide in: measure once the slide has finished
  const above = async (testid: string) => {
    await expect.poll(async () => { const b = await page.getByTestId(testid).boundingBox(); return b ? b.y + b.height : Infinity }, { message: `${testid} ends above the band` }).toBeLessThanOrEqual(fb.y + 1)
  }
  await above('pad')
  await app.key('files').tap(); await above('panel-files'); await app.files.close.tap()
  await app.key('term').tap(); await above('panel-term'); await app.term.close.tap()
  await app.key('agent').tap(); await above('panel-agent'); await app.agent.close.tap()
})
