// Regression: on iOS, xterm grabbed focus on every tap so the keyboard flickered / typing went nowhere.
// Taps on the agent / raw terminal screen must keep focus on the one hidden textarea, and keys must reach the pty.
import type { Page } from '@playwright/test'
import { onPath } from '../lib/env'
import { expect, test } from '../lib/ui'

/** Record text sent on /ws/pty sockets. */
function ptySent(page: Page) {
  const sent: string[] = []
  page.on('websocket', (ws) => {
    if (!ws.url().includes('/ws/pty')) return
    ws.on('framesent', (f) => sent.push(typeof f.payload === 'string' ? f.payload : f.payload.toString()))
  })
  return sent
}
const inputFocused = (page: Page) => page.evaluate(() => document.activeElement?.getAttribute('data-testid') === 'input')

async function tapThriceKeepsFocus(page: Page, tapTarget: string, sent: string[], word: string) {
  // keys typed before the program draws (opencode's cold start) have nowhere to go yet
  await expect.poll(() => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('').trim().length), { timeout: 45_000 }).toBeGreaterThan(0)
  for (let i = 0; i < 3; i++) {
    await page.getByTestId(tapTarget).tap()
    await page.waitForTimeout(300)
    expect(await inputFocused(page), `focus after tap ${i + 1} on ${tapTarget}`).toBe(true)
  }
  await page.keyboard.type(word)
  // the pty socket may predate the listener (opened at load or on takeover): the echo on screen counts too
  const screen = () => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('\n'))
  await expect.poll(async () => sent.join('').includes(word) || (await screen()).includes(word), { message: `${word} reached the pty` }).toBe(true)
  // don't leave the word on the shared shell's prompt for the next test
  for (let i = 0; i < word.length; i++) await page.keyboard.press('Backspace')
}

test('agent: the prompt field keeps focus through screen taps and its text reaches the pty', async ({ page, app }) => {
  test.skip(!onPath('opencode'), 'opencode is not installed')
  test.setTimeout(90_000)
  const sent = ptySent(page)
  await app.key('agent').tap()
  await expect(app.agent.screen).toBeVisible()
  const field = page.getByTestId('agent-input')
  await expect(field).toBeFocused()
  await expect.poll(() => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('').trim().length), { timeout: 45_000 }).toBeGreaterThan(0)
  // taps on the screen click inside opencode; they must not take the keyboard away
  for (let i = 0; i < 3; i++) { await page.getByTestId('agent-tap').tap(); await page.waitForTimeout(300); await expect(field).toBeFocused() }
  await page.keyboard.type('hxq')
  await expect(field).toHaveValue('hxq')
  const screen = () => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('\n'))
  await expect.poll(async () => sent.join('').includes('hxq') || (await screen()).includes('hxq'), { message: 'hxq reached the pty' }).toBe(true)
  // edits in the middle become backspaces plus the new tail
  // the way autocorrect replaces a word: a new value and one input event. (Playwright's fill selects
  // all first, and the field deliberately snaps the caret back to the end, so fill would append.)
  await field.evaluate((el: HTMLTextAreaElement) => { el.value = 'hxz'; el.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertReplacementText' })) })
  await expect.poll(() => sent.join('').includes('\\u007fz') || sent.join('').includes('\x7fz')).toBe(true)
  for (let i = 0; i < 3; i++) await page.keyboard.press('Backspace')
  await expect(field).toHaveValue('')
  await app.agent.close.tap()
})

test('terminal raw view: repeated taps keep focus and keys reach the pty', async ({ page, app }) => {
  const sent = ptySent(page)
  await app.key('term').tap()
  await expect(app.term.panel).toBeVisible()
  await app.term.panel.getByRole('button', { name: /raw/i }).tap()
  await tapThriceKeepsFocus(page, 'term-tap', sent, 'hxr')
  await app.term.close.tap()
})

test('git commit message keeps focus after one tap', async ({ page, app, ed }) => {
  await ed.open('gamma/a.txt')
  await app.key('files').tap()
  await app.files.tabGit.tap()
  await app.git.message.tap()
  await expect(app.git.message).toBeFocused()
  await page.waitForTimeout(1000)
  await expect(app.git.message).toBeFocused()
})
