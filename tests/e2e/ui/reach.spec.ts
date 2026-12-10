// Getting to things on a phone: text search in the Files panel, the image viewer, ?file= links,
// and discarding a file's changes from the Git panel.
import fs from 'node:fs'
import { BASE, disk, onPath, scratch, writeDisk } from '../lib/env'
import { git } from '../lib/fixtures'
import { expect, show, test } from '../lib/ui'

test('text search finds a line and opens the file there', async ({ page, app, ed }) => {
  const word = `reach${Date.now().toString(36)}`
  const wire = scratch('search.txt', `one\ntwo\n  three ${word} four\n`)
  await show(ed, app, wire)
  await app.key('files').tap()
  await page.getByTestId('find-text').tap()
  await page.getByTestId('file-search').fill(word)
  const hit = page.getByTestId('grep-hit').filter({ hasText: word }).first()
  await expect(hit).toBeVisible({ timeout: 10_000 })
  await expect(hit).toHaveAttribute('data-line', '3')
  await hit.tap()
  await expect(app.files.panel).toBeHidden()
  await expect(app.docName).toHaveText(new RegExp(`${wire.split('/').pop()!.replace('.', '\\.')}$`))
  await expect(app.status.pos).toHaveText('3:9')
})

test('an image opens in the viewer, not as text, and closes back to the editor', async ({ page, app, ed }) => {
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg==', 'base64')
  fs.mkdirSync(disk('beta/t'), { recursive: true })
  fs.writeFileSync(disk('beta/t/viewer.png'), png)
  await show(ed, app, scratch('before-image.txt', 'x\n'))
  await page.goto(BASE() + '/?file=beta/t/viewer.png')
  const v = page.getByTestId('image-viewer')
  await expect(v).toBeVisible({ timeout: 10_000 })
  await expect(v.locator('img')).toHaveJSProperty('naturalWidth', 1)
  await expect(v).toContainText('1×1')
  await page.getByTestId('image-close').tap()
  await expect(v).toBeHidden()
  await expect(app.pad).toBeVisible()
})

test('a ?file= link opens the file at its line and column, then leaves the address', async ({ page, app }) => {
  const wire = scratch('link.txt', 'alpha\nbravo charlie\n')
  await page.goto(BASE() + `/?file=${wire}:2:7`)
  await expect(app.docName).toHaveText(/link\.txt$/, { timeout: 10_000 })
  await expect(app.status.pos).toHaveText('2:7')
  await expect.poll(() => page.url()).not.toContain('file=')
})

test('discard is two taps under the diff and restores the file', async ({ page, app }) => {
  // a committed file of its own: other specs change gamma's a.txt
  const name = `discard-${Date.now().toString(36)}.txt`
  const before = 'kept\n'
  writeDisk(`gamma/${name}`, before)
  git(disk('gamma'), 'add', name); git(disk('gamma'), 'commit', '-q', '-m', 'discard base'); git(disk('gamma'), 'push', '-q')
  writeDisk(`gamma/${name}`, before + 'ui scribble\n')
  await app.key('files').tap()
  await app.files.tabGit.tap()
  await page.getByTestId('git-repo').tap()
  await page.getByTestId('git-repo-item').filter({ hasText: 'gamma' }).first().tap()
  const row = page.getByTestId('git-file').filter({ hasText: name })
  await row.locator('.path').tap()
  const btn = page.getByTestId('git-discard')
  await expect(btn).toHaveText(/discard changes/)
  await btn.tap()
  await expect(btn).toHaveText(/tap again/)
  expect(fs.readFileSync(disk(`gamma/${name}`), 'utf8')).toContain('ui scribble') // one tap does nothing
  await btn.tap()
  await expect.poll(() => fs.readFileSync(disk(`gamma/${name}`), 'utf8')).toBe(before)
  await expect(row).toHaveCount(0)
  git(disk('gamma'), 'status', '--short') // still a healthy repo
})

test('markdown preview opens from the top bar, follows a link into the project, and closes', async ({ page, app, ed }) => {
  const target = scratch('target.txt', 'a\nb\nc\n')
  const md = scratch('readme.md', `# Hello phone\n\nGo to [the target](${target.split('/').pop()}#L3).\n`)
  await show(ed, app, md)
  await page.getByTestId('preview-open').tap()
  const pv = page.getByTestId('preview')
  await expect(pv.locator('h1')).toHaveText('Hello phone')
  await pv.getByRole('link', { name: 'the target' }).tap()
  await expect(pv).toBeHidden()
  await expect(app.docName).toHaveText(/target\.txt$/)
  await expect(app.status.pos).toHaveText(/^3:/)
})

test('no preview button on a file that is not Markdown', async ({ page, app, ed }) => {
  await show(ed, app, scratch('plain.txt', 'x\n'))
  await expect(page.getByTestId('preview-open')).toHaveCount(0)
})

test('git panel: stage one hunk, make and leave a branch, stash and pop', async ({ page, app }) => {
  const g = disk('gamma')
  const fname = `ui-hunks-${Date.now().toString(36)}.txt` // its own file each run: the suite runs once per phone size
  const base = Array.from({ length: 20 }, (_, i) => `row ${i + 1}`).join('\n') + '\n'
  fs.writeFileSync(`${g}/${fname}`, base)
  git(g, 'add', fname); git(g, 'commit', '-q', '-m', 'ui hunks base'); git(g, 'push', '-q')
  fs.writeFileSync(`${g}/${fname}`, base.replace('row 2\n', 'row two\n').replace('row 19\n', 'row nineteen\n'))
  await app.key('files').tap()
  await app.files.tabGit.tap()
  await page.getByTestId('git-repo').tap()
  await page.getByTestId('git-repo-item').filter({ hasText: 'gamma' }).first().tap()
  await page.getByTestId('git-file').filter({ hasText: fname }).locator('.path').tap()
  await expect(page.locator('[data-testid=git-hunk][data-kind=unstaged]')).toHaveCount(2)
  await page.getByTestId('git-hunk-stage').last().tap()
  await expect(page.locator('[data-testid=git-hunk][data-kind=staged]')).toHaveCount(1)
  await expect(page.locator('[data-testid=git-hunk][data-kind=unstaged]')).toHaveCount(1)
  // stash everything, then pop it back
  await page.getByTestId('git-stash').tap()
  await expect(page.getByTestId('git-stash-row')).toBeVisible()
  await expect(page.getByTestId('git-file').filter({ hasText: fname })).toHaveCount(0)
  await page.getByTestId('git-stash-pop').tap()
  await expect(page.getByTestId('git-file').filter({ hasText: fname })).toHaveCount(1)
  await expect(page.getByTestId('git-stash-row')).toHaveCount(0)
  git(g, 'checkout', '--', fname); git(g, 'reset', '-q')
  // a new branch from the list, then back to main
  const name = `ui-${Date.now().toString(36)}`
  await page.getByTestId('git-branch-pick').tap()
  await page.getByTestId('git-new-branch').fill(name)
  await page.getByTestId('git-new-branch').press('Enter')
  await expect(page.getByTestId('git-branch')).toHaveText(name)
  await page.getByTestId('git-branch-pick').tap()
  await page.locator(`[data-testid=git-branch-item][data-name=main]`).tap()
  await expect(page.getByTestId('git-branch')).toHaveText('main')
  git(g, 'branch', '-q', '-D', name)
})

test('agent: an image from the picker is uploaded and its path pasted into the prompt', async ({ page, app }) => {
  test.skip(!onPath('opencode'), 'opencode is not installed')
  const sent: string[] = []
  page.on('websocket', (ws) => { if (ws.url().includes('/ws/pty')) ws.on('framesent', (f) => sent.push(String(f.payload))) })
  await app.key('agent').tap()
  await expect(app.agent.screen).toBeVisible()
  // opencode turns on bracketed paste once it has drawn its screen
  await expect.poll(() => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('').trim().length), { timeout: 45_000 }).toBeGreaterThan(0)
  await page.waitForTimeout(1000)
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg==', 'base64')
  await page.getByTestId('agent-key-img').tap()
  await expect(page.getByTestId('upload-sheet')).toBeVisible()
  await page.getByTestId('upload-photos').setInputFiles({ name: 'shot.png', mimeType: 'image/png', buffer: png })
  await page.getByTestId('upload-send').tap()
  // a bracketed paste of the uploaded file's absolute path
  await expect.poll(() => sent.join('')).toMatch(/\\u001b\[200~\/[^"]*uploads\/\d+-shot\.png\\u001b\[201~/)
  await app.agent.close.tap()
})

test('files: upload into an open folder from its row', async ({ page, app }) => {
  await app.key('files').tap()
  const proj = page.locator('[data-testid=tree-item][data-path=beta]')
  // the current project may already be open: open it only if its buttons aren't showing
  if (!(await proj.locator('.add').first().isVisible())) await proj.locator('.lbl').tap()
  await proj.getByTestId('upload-open').tap()
  await expect(page.getByTestId('upload-sheet')).toContainText('upload to beta')
  await page.getByTestId('upload-files').setInputFiles({ name: 'from phone.txt', mimeType: 'text/plain', buffer: Buffer.from('hi from the phone\n') })
  await page.getByTestId('upload-send').tap()
  await expect.poll(() => fs.existsSync(disk('beta/from-phone.txt'))).toBe(true)
  fs.rmSync(disk('beta/from-phone.txt'))
})

test('files: a one-line stats footer for the folder in view opens to the full block', async ({ page, app, ed }) => {
  await show(ed, app, 'alpha/src/main.rs')
  await app.key('files').tap()
  const cs = page.getByTestId('code-stats')
  await expect(cs).toContainText(/rust [\d.]+k?.* · \d+ files · team \$/i, { timeout: 15_000 })
  await cs.locator('.one').tap()
  const full = page.getByTestId('code-stats-full')
  await expect(full).toContainText('team $')
  await expect(full).toContainText('model $')
  await expect(full.locator('.lg').first()).toContainText('Rust')
})

test('git panel: a commit in the history opens its details and a file diff', async ({ page, app }) => {
  await app.key('files').tap()
  await app.files.tabGit.tap()
  await page.getByTestId('git-repo').tap()
  await page.getByTestId('git-repo-item').filter({ hasText: 'alpha' }).first().tap()
  await page.getByTestId('git-log-item').filter({ hasText: 'init alpha' }).tap()
  await expect(page.getByTestId('git-log-item').filter({ hasText: 'init alpha' })).toHaveClass(/open/)
  const c = page.getByTestId('git-commit')
  await expect(c.getByTestId('git-commit-file').first()).toBeVisible()
  await c.getByTestId('git-commit-file').first().tap()
  await expect(c.locator('pre.diff')).toBeVisible()
})

test('server log opens in the editor from the quick switcher', async ({ page, app }) => {
  await app.key('space').tap()
  await page.keyboard.type('server log')
  await page.keyboard.press('Enter')
  await expect(app.docName).toHaveText(/scratch/)
  await expect(page.getByTestId('editor')).toContainText('INFO')
})

test('agent: the session list starts another claude, lists it, and closes it', async ({ page, app }) => {
  test.skip(!onPath('claude') || !process.env.HXGO_E2E_AGENT, 'set HXGO_E2E_AGENT=1 with claude installed')
  const urls: string[] = []
  page.on('websocket', (ws) => urls.push(ws.url()))
  await app.key('agent').tap()
  await page.getByTestId('agent-switch').tap()
  await page.getByTestId('agent-new-claude').tap()
  await page.getByTestId('agent-switch').tap()
  await page.getByTestId('agent-new-claude').tap()
  // the session it just started: the last claude pty it connected to (claude-2, or higher when the
  // suite's earlier phone sizes left some running)
  await expect.poll(() => urls.filter((u) => /kind=claude/.test(u)).length).toBeGreaterThanOrEqual(2)
  const id = /id=(claude-\d+)/.exec(urls.filter((u) => /id=claude-\d+&kind=claude/.test(u)).at(-1) || '')?.[1]
  expect(id).toBeTruthy()
  await page.getByTestId('agent-switch').tap()
  await expect(page.locator(`[data-testid=agent-session][data-id=${id}]`)).toBeVisible()
  await expect(page.locator(`[data-testid=agent-session][data-id=${id}] .kd`)).toHaveText(/claude/i)
  await page.getByTestId('agent-close-session').tap()
  await page.getByTestId('agent-switch').tap()
  await expect(page.locator(`[data-testid=agent-session][data-id=${id}]`)).toHaveCount(0)
  await app.agent.close.tap()
})

test('agent: the CLAUDE and OPENCODE tags switch between the two agents', async ({ page, app }) => {
  test.skip(!onPath('claude') || !onPath('opencode') || !process.env.HXGO_E2E_AGENT, 'set HXGO_E2E_AGENT=1 with claude and opencode installed')
  const urls: string[] = []
  page.on('websocket', (ws) => urls.push(ws.url()))
  await app.key('agent').tap()
  await page.getByTestId('agent-kind-claude').tap()
  await expect.poll(() => urls.at(-1) || '').toMatch(/kind=claude/)
  await page.getByTestId('agent-kind-opencode').tap()
  await expect.poll(() => urls.at(-1) || '').toMatch(/kind=opencode/)
  await expect(page.getByTestId('agent-kind-opencode')).not.toHaveClass(/off/)
  await app.agent.close.tap()
})

test('open files: the name in the top bar lists them; switch, close one, close an unsaved one with two taps', async ({ page, app, ed }) => {
  const a = scratch('tab-a.txt', 'a\n'), b = scratch('tab-b.txt', 'b\n')
  await ed.open(a); await ed.open(b)
  await ed.cmds('insert_mode'); await ed.send({ t: 'input', seq: 7001, text: 'x' }); await ed.cmd('normal_mode') // b unsaved
  await page.getByTestId('buffers-open').tap()
  const row = (w: string) => page.locator(`[data-testid=buffer][data-path="${w}"]`)
  await expect(row(a)).toBeVisible()
  await expect(row(b)).toContainText('[+]')
  await row(a).locator('.nm').tap()
  await expect(app.docName).toHaveText(/tab-a\.txt$/)
  await page.getByTestId('buffers-open').tap()
  await row(b).getByTestId('buffer-close').tap()
  await expect(row(b).getByTestId('buffer-close')).toHaveText('discard?')
  await row(b).getByTestId('buffer-close').tap()
  await expect(row(b)).toHaveCount(0)
  await expect(app.docName).toHaveText(/tab-a\.txt$/) // still on the file you were on
  await page.getByTestId('buffers-browse').tap()
  await expect(app.files.panel).toBeVisible()
})

test('an image pasted in the agent is uploaded and its path pasted; the viewer closes with a swipe down', async ({ page, app }) => {
  test.skip(!onPath('opencode'), 'opencode is not installed')
  const sent: string[] = []
  page.on('websocket', (ws) => { if (ws.url().includes('/ws/pty')) ws.on('framesent', (f) => sent.push(String(f.payload))) })
  await app.key('agent').tap()
  await expect.poll(() => page.locator('.xterm-rows').allInnerTexts().then((t) => t.join('').trim().length), { timeout: 45_000 }).toBeGreaterThan(0)
  await page.waitForTimeout(1000)
  await page.getByTestId('agent-input').evaluate(async (el) => {
    const b64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg=='
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))
    const dt = new DataTransfer(); dt.items.add(new File([bytes], 'image.png', { type: 'image/png' }))
    el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }))
  })
  await expect.poll(() => sent.join('')).toMatch(/uploads\/\d+-pasted-\d+\.png/)
  await app.agent.close.tap()
  // the viewer: a drag down at fit size closes it
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg==', 'base64')
  fs.mkdirSync(disk('beta/t'), { recursive: true }); fs.writeFileSync(disk('beta/t/swipe.png'), png)
  await page.goto(BASE() + '/?file=beta/t/swipe.png')
  const body = page.getByTestId('image-body')
  await expect(body.locator('img')).toHaveJSProperty('naturalWidth', 1)
  await body.evaluate((el) => {
    const t = (y: number) => new Touch({ identifier: 1, target: el, clientX: 200, clientY: y })
    el.dispatchEvent(new TouchEvent('touchstart', { touches: [t(200)], changedTouches: [t(200)], bubbles: true, cancelable: true }))
    el.dispatchEvent(new TouchEvent('touchmove', { touches: [t(420)], changedTouches: [t(420)], bubbles: true, cancelable: true }))
    el.dispatchEvent(new TouchEvent('touchend', { touches: [], changedTouches: [t(420)], bubbles: true, cancelable: true }))
  })
  await expect(page.getByTestId('image-viewer')).toBeHidden()
})

test('the status bar shows blame for the cursor line, and the node name once something is selected', async ({ app, ed }) => {
  await show(ed, app, 'alpha/src/lib.rs')
  await expect(app.status.msg).toContainText('init alpha', { timeout: 5000 })
  await app.key('expand_selection').tap()
  await expect(app.status.msg).toContainText('sel:')
})
