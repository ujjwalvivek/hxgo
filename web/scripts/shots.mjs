// Screenshots of every screen against the mock (npm run build && npm run mock first).
// CHROME=/path/to/chrome overrides the browser; OUT=dir sets the output folder.
import { chromium } from 'playwright'
import fs from 'node:fs'
const URL = process.env.URL || 'http://127.0.0.1:8788/'
const OUT = process.env.OUT || 'shots'
fs.mkdirSync(OUT, { recursive: true })
const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined })
const ctx = await browser.newContext({ viewport: { width: Number(process.env.W || 390), height: Number(process.env.H || 844) }, deviceScaleFactor: 2, isMobile: true, hasTouch: true })
const page = await ctx.newPage()
const errors = []
page.on('pageerror', (e) => errors.push(e.message)); page.on('console', (m) => m.type() === 'error' && errors.push(m.text()))
const t = (id) => page.getByTestId(id)
const wait = (ms) => page.waitForTimeout(ms)
async function check(name) {
  const bad = await page.evaluate(() => {
    const W = innerWidth, out = []
    for (const el of document.querySelectorAll('body *')) {
      const cs = getComputedStyle(el)
      if (cs.visibility === 'hidden' || cs.display === 'none') continue
      const r = el.getBoundingClientRect()
      if (!r.width) continue
      if (r.right > W + 0.5 && !el.closest('.scroll,.chips,.keys,.xterm')) out.push(`wide ${el.tagName}.${el.className} ${Math.round(r.right)}`)
      if (parseFloat(cs.borderTopLeftRadius) > 0 || parseFloat(cs.borderBottomRightRadius) > 0) out.push(`round ${el.tagName}.${el.className}`)
    }
    return out.slice(0, 8)
  })
  if (bad.length) console.log(name, bad)
  await page.screenshot({ path: `${OUT}/${name}.png` })
}
await page.goto(URL)
await wait(120)
await page.screenshot({ path: `${OUT}/0-splash.png` })
await page.waitForSelector('[data-testid=line]')
await wait(400)
await check('1-editor')
await page.locator('[data-cmd=expand_selection]').tap(); await wait(200)
await check('2-grow')
await page.locator('[data-cmd=space]').tap(); await wait(150)
await check('3-space-menu')
await page.locator('[data-testid=switcher] .x').first().tap()
await page.locator('[data-cmd=insert_mode]').tap(); await wait(150)
await page.keyboard.type('abc'); await wait(250)
await check('4-insert')
await page.locator('[data-key=Esc]').tap(); await wait(200)
await page.locator('[data-cmd=files]').tap(); await wait(500)
await check('5-files')
await t('file-search').fill('mai'); await wait(400)
await check('6-find')
await t('file-search').fill('')
await t('tab-git').tap(); await wait(400)
await t('git-file').first().locator('button').first().tap(); await wait(300)
await check('7-git')
await t('git-repo').tap(); await wait(300)
await check('7b-repos')
await t('git-repo').tap()
await t('panel-close').tap()
await page.locator('[data-cmd=term]').tap(); await wait(600)
for (const c of ['cargo run', 'cargo test', 'git status']) { await page.keyboard.type(c); await page.keyboard.press('Enter'); await wait(1300) }
await page.keyboard.type('cargo r'); await wait(200)
await check('8-term')
await t('term-close').tap(); await wait(300)
await page.locator('[data-cmd=agent]').tap(); await wait(600)
await page.keyboard.type('add a --reverse flag'); await wait(200); await page.keyboard.press('Enter'); await wait(900)
await check('9-agent')
console.log(errors.length ? 'ERRORS:\n' + errors.join('\n') : 'no console errors')
await browser.close()
