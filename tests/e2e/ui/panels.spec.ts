// Files + Git panel (left, 88%), Terminal (full screen), Agent (full screen).
import { disk, onPath, writeDisk } from '../lib/env'
import { git } from '../lib/fixtures'
import { Api } from '../lib/test'
import { expect, keyboardDown, lineText, padBlocked, show, test } from '../lib/ui'

test.describe('files panel', () => {
  test('opens at 88% width over a dimmed editor and hides the pad', async ({ page, app }) => {
    await app.key('files').tap()
    await expect(app.files.panel).toBeVisible()
    const w = page.viewportSize()!.width
    const b = (await app.files.panel.boundingBox())!
    expect(b.x).toBeLessThanOrEqual(1)
    expect(b.width / w).toBeGreaterThan(0.85)
    expect(b.width / w).toBeLessThan(0.91)
    await expect.poll(() => padBlocked(page), { message: 'pad must not be tappable under the panel' }).toBe(true)
    expect(await keyboardDown(page)).toBe(true)
  })

  test('closes with ✕ and with a tap on the dimmed editor', async ({ page, app }) => {
    await app.key('files').tap()
    await app.files.close.tap()
    await expect(app.files.panel).toBeHidden()
    await expect(app.pad).toBeVisible()
    await app.key('files').tap()
    const vp = page.viewportSize()!
    await page.touchscreen.tap(vp.width - 10, vp.height / 2)
    await expect(app.files.panel).toBeHidden()
  })

  test('tree shows projects with git markers and hides ignored folders', async ({ page, app }) => {
    await app.key('files').tap()
    await expect(app.files.item('alpha')).toBeVisible()
    await expect(app.files.item('beta')).toBeVisible()
    if (!(await app.files.item('alpha/src').isVisible())) await app.files.item('alpha').tap()
    if (!(await app.files.item('alpha/src/main.rs').isVisible())) await app.files.item('alpha/src').tap()
    await expect(app.files.item('alpha/src/main.rs')).toHaveAttribute('data-git', 'M')
    await expect(app.files.item('alpha/src')).toHaveAttribute('data-git', 'M')
    await expect(app.files.item('alpha/notes.txt')).toHaveAttribute('data-git', 'A')
    for (const h of ['alpha/target', 'alpha/node_modules', 'alpha/ignored', 'alpha/.git']) expect(await app.files.item(h).count(), h).toBe(0)
    expect(await keyboardDown(page)).toBe(true)
  })

  test('tapping a file in the tree opens it and closes the panel', async ({ page, app }) => {
    await app.key('files').tap()
    if (!(await app.files.item('beta/hello.txt').isVisible())) await app.files.item('beta').tap()
    await app.files.item('beta/hello.txt').tap()
    await expect(app.files.panel).toBeHidden()
    await expect(app.docName).toHaveText(/(^|\/)hello\.txt$/)
    expect(await lineText(page, 0)).toBe('hello from beta')
  })

  test('fuzzy search: focuses the input, lists results, opens the pick', async ({ page, app }) => {
    await app.key('files').tap()
    await app.files.search.tap()
    await expect(app.files.search).toBeFocused()
    await page.keyboard.type('lib.rs')
    await expect(app.files.result('alpha/src/lib.rs')).toBeVisible()
    await expect(app.files.results.first()).toHaveAttribute('data-path', 'alpha/src/lib.rs')
    await app.files.result('alpha/src/lib.rs').tap()
    await expect(app.files.panel).toBeHidden()
    await expect(app.docName).toHaveText(/(^|\/)lib\.rs$/)
    expect(await lineText(page, 0)).toBe('pub fn add(a: i32, b: i32) -> i32 {')
    expect(await keyboardDown(page)).toBe(true)
  })

  test('search results stay above the keyboard (list shrinks with visualViewport)', async ({ page, app }) => {
    await app.key('files').tap()
    await app.files.search.tap()
    await page.keyboard.type('t')
    // Emulate the iOS keyboard taking ~40% of the screen by shrinking the viewport, as visualViewport would.
    const vp = page.viewportSize()!
    await page.setViewportSize({ width: vp.width, height: Math.round(vp.height * 0.6) })
    await expect(app.files.search).toBeInViewport({ ratio: 1 })
    await expect(app.files.results.first()).toBeInViewport()
    await page.setViewportSize(vp)
  })

  test('+ New project creates one', async ({ page, app, api }) => {
    const name = `ui-proj-${Date.now().toString(36)}`
    await app.key('files').tap()
    await app.files.newProject.tap()
    await app.files.newProjectName.fill(name)
    await page.getByTestId('new-project-create').tap()
    await expect(app.files.item(name)).toBeVisible()
    expect((await api.get('/api/projects')).projects.map((p: any) => p.name)).toContain(name)
  })
})

/** Make sure the Git tab shows `project` (it has a repo picker). */
async function gitRepo(app: any, project: string) {
  await expect(app.git.repo).toBeVisible()
  if (!(await app.git.repo.innerText()).includes(project)) {
    await app.git.repo.tap()
    await app.git.repoItem(project).first().tap()
  }
  await expect(app.git.repo).toContainText(project)
}

test.describe('git panel', () => {
  test('branch, ahead/behind, changed files with counts', async ({ app, ed }) => {
    await show(ed, app, 'alpha/src/lib.rs')
    await app.key('files').tap()
    await app.files.tabGit.tap()
    await gitRepo(app, 'alpha')
    await expect(app.git.branch).toContainText('main')
    await expect(app.git.ahead).toHaveText(/0/)
    await expect(app.git.behind).toHaveText(/0/)
    const f = app.git.file('src/main.rs')
    await expect(f).toBeVisible()
    await expect(f).toContainText('+2')
    await expect(f).toContainText(/[−-]1/)
    await expect(app.git.file('notes.txt')).toBeVisible()
    await expect(app.git.log.first()).toContainText('second commit')
  })

  test('stage toggle stages and unstages for real', async ({ app, ed }) => {
    const api = new Api()
    await show(ed, app, 'alpha/src/lib.rs')
    await app.key('files').tap()
    await app.files.tabGit.tap()
    await gitRepo(app, 'alpha')
    try {
      await app.git.stage('src/main.rs').tap()
      await expect(app.git.stage('src/main.rs')).toHaveAttribute('aria-pressed', 'true')
      await expect.poll(async () => (await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'src/main.rs').staged).toBe(true)
      await app.git.stage('src/main.rs').tap()
      await expect(app.git.stage('src/main.rs')).toHaveAttribute('aria-pressed', 'false')
      await expect.poll(async () => (await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'src/main.rs').staged).toBe(false)
    } finally { git(disk('alpha'), 'reset', '-q') }
  })

  test('commit and push from the phone', async ({ page, app, ed }) => {
    const api = new Api()
    const name = `ui-${Date.now().toString(36)}.txt`
    // gamma is shared by every project and the protocol git tests: start level with its remote
    git(disk('gamma'), 'push', '-q', '-f', 'origin', 'HEAD:main')
    writeDisk(`gamma/${name}`, 'from the phone\n')
    await show(ed, app, 'gamma/a.txt')
    await app.key('files').tap()
    await app.files.tabGit.tap()
    await gitRepo(app, 'gamma')
    await app.git.stage(name).tap()
    await app.git.message.tap()
    await page.keyboard.type(`ui commit ${name}`)
    await app.git.commit.tap()
    await expect(app.git.log.first()).toContainText(`ui commit ${name}`)
    await expect(app.git.ahead).toHaveText(/1/)
    await app.git.push.tap()
    await expect(app.git.ahead).toHaveText(/0/, { timeout: 15_000 })
    expect((await api.get('/api/git?project=gamma')).ahead).toBe(0)
  })

  test('refreshes when files change on disk', async ({ app, ed }) => {
    await show(ed, app, 'gamma/a.txt')
    await app.key('files').tap()
    await app.files.tabGit.tap()
    await gitRepo(app, 'gamma')
    const name = `appear-${Date.now().toString(36)}.txt`
    writeDisk(`gamma/${name}`, 'x\n')
    await expect(app.git.file(name)).toBeVisible({ timeout: 5000 })
    git(disk('gamma'), 'clean', '-fq', '--', name)
  })
})

// the terminal is fish on Linux and pwsh on Windows: the same checks, each shell's own commands
const WIN = process.platform === 'win32'
const T = WIN
  ? { calc: 'Write-Output (6*7)', fail3: 'cmd /c exit 3', cd: (d: string) => `Set-Location '${d}'`, cdWord: 'Set-Location',
      boom: 'Write-Output "error: src/lib.rs:2:5: boom"; cmd /c exit 1', ls: 'Get-ChildItem src', echo: (t: string) => `Write-Output ${t}`, clear: 'cls' }
  : { calc: 'math 6 \\* 7', fail3: 'sh -c "exit 3"', cd: (d: string) => `cd '${d}'`, cdWord: 'cd ',
      boom: 'echo "error: src/lib.rs:2:5: boom"; false', ls: 'ls src', echo: (t: string) => `echo ${t}`, clear: 'clear' }

test.describe('terminal', () => {
  test.describe.configure({ timeout: 60_000 })

  test('full screen, runs a command, folds it into a ✓ block', async ({ page, app, ed }) => {
    await show(ed, app, 'alpha/src/lib.rs')
    await app.key('term').tap()
    await expect(app.term.panel).toBeVisible()
    const vp = page.viewportSize()!
    const b = (await app.term.panel.boundingBox())!
    expect(b.width).toBeGreaterThanOrEqual(vp.width - 1)
    expect(b.height).toBeGreaterThan(vp.height * 0.9)
    await app.term.input.tap()
    await page.keyboard.type(T.calc)
    await app.term.run.tap()
    const block = app.term.blocks.filter({ hasText: T.calc }).last()
    await expect(block).toHaveAttribute('data-status', 'ok', { timeout: 20_000 })
    await expect(block).toContainText('42')
  })

  test('failing command gets a ✗ block', async ({ page, app }) => {
    await app.key('term').tap()
    await app.term.input.tap()
    await page.keyboard.type(T.fail3)
    await page.keyboard.press('Enter')
    await expect(app.term.blocks.filter({ hasText: T.fail3 }).last()).toHaveAttribute('data-status', 'err', { timeout: 20_000 })
  })

  test('tapping a file:line in the output opens it in the editor', async ({ page, app, ed }) => {
    await show(ed, app, 'alpha/src/lib.rs')
    await app.key('term').tap()
    await app.term.input.tap()
    // the shell is shared across tests and may sit in another project: refs resolve against the
    // cwd the command started in, so move there with a command of its own first
    await page.keyboard.type(T.cd(disk('alpha')))
    await page.keyboard.press('Enter')
    await expect(app.term.blocks.filter({ hasText: T.cdWord }).last()).toHaveAttribute('data-status', 'ok', { timeout: 20_000 })
    await page.keyboard.type(T.boom)
    await page.keyboard.press('Enter')
    const block = app.term.blocks.filter({ hasText: 'boom' }).last()
    await expect(block).toHaveAttribute('data-status', 'err', { timeout: 20_000 })
    await block.getByTestId('term-ref').filter({ hasText: 'src/lib.rs:2' }).last().tap()
    await expect(app.term.panel).toBeHidden()
    await expect(app.docName).toHaveText(/(^|\/)lib\.rs$/)
    await expect(app.status.pos).toHaveText(/^2:5$/)
  })

  test('ls keeps each name whole at phone width', async ({ page, app }) => {
    await app.key('term').tap()
    await app.term.input.tap()
    await page.keyboard.type(`${T.cd(disk('alpha'))}; ${T.ls}`)
    await page.keyboard.press('Enter')
    const block = app.term.blocks.filter({ hasText: T.ls }).last()
    await expect(block).toHaveAttribute('data-status', 'ok', { timeout: 20_000 })
    // pwsh's stock table starts names past column 50 and wraps them at a phone's ~55 columns
    await expect(block.locator('pre')).toContainText(/(^|\s)lib\.rs(\s|$)/)
  })

  test('each block keeps its own output; clearing starts the list over', async ({ page, app }) => {
    await app.key('term').tap()
    await app.term.input.tap()
    const run = async (cmd: string) => {
      await page.keyboard.type(cmd); await page.keyboard.press('Enter')
      await expect(app.term.blocks.filter({ hasText: cmd }).last()).toHaveAttribute('data-status', 'ok', { timeout: 20_000 })
    }
    await run(T.echo('blk-aaa'))
    await run(T.echo('blk-bbb'))
    const a = app.term.blocks.filter({ hasText: T.echo('blk-aaa') }).last()
    await expect(a.locator('pre')).toHaveText('blk-aaa')
    await page.keyboard.type(T.clear); await page.keyboard.press('Enter')
    await expect(app.term.blocks.filter({ hasText: 'blk-aaa' })).toHaveCount(0)
    await run(T.echo('blk-ccc'))
    await expect(app.term.blocks.filter({ hasText: T.echo('blk-ccc') }).last().locator('pre')).toHaveText('blk-ccc')
  })

  test('closing returns to the editor with the pad', async ({ app }) => {
    await app.key('term').tap()
    await app.term.close.tap()
    await expect(app.term.panel).toBeHidden()
    await expect(app.pad).toBeVisible()
  })
})

test.describe('agent', () => {
  test('opens full screen with the opencode screen, zoom controls, and closes again', async ({ page, app }) => {
    await app.key('agent').tap()
    await expect(app.agent.panel).toBeVisible()
    await expect.poll(async () => (await app.agent.panel.boundingBox())?.width ?? 0).toBeGreaterThanOrEqual(page.viewportSize()!.width - 1)
    await expect(app.agent.screen).toBeVisible()
    // 0.99: fractional viewport heights leave a sub-pixel sliver outside on some phones
    for (const b of [app.agent.zoomIn, app.agent.zoomOut, app.agent.restart, app.agent.close]) await expect(b).toBeInViewport({ ratio: 0.99 })
    await expect.poll(() => padBlocked(page)).toBe(true) // after the slide-in
    await app.agent.close.tap()
    await expect(app.agent.panel).toBeHidden()
    await expect(app.pad).toBeVisible()
  })

  test('agent screen connects to the opencode pty', async ({ page, app }) => {
    test.skip(!onPath('opencode'), 'opencode is not installed')
    const urls: string[] = []
    page.on('websocket', (ws) => urls.push(ws.url()))
    await app.key('agent').tap()
    await expect(app.agent.screen).toBeVisible()
    await expect.poll(() => urls.some((u) => u.includes('/ws/pty') && u.includes('kind=opencode'))).toBe(true)
    // taps on the agent screen land on its tap layer, which focuses the hidden input
    await page.getByTestId('agent-tap').tap()
    expect(await page.evaluate(() => document.activeElement?.tagName)).toMatch(/TEXTAREA|INPUT/)
    await app.agent.close.tap()
  })
})
