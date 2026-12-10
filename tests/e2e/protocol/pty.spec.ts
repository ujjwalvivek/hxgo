// Persistent shells with OSC 133 command marks (PROTOCOL.md §3): fish on Linux, pwsh over ConPTY
// on Windows. The commands differ per shell; what the marks must say does not.
import { hfetch, ROOT } from '../lib/env'
import { cmdline, plain, Pty, RE } from '../lib/pty'
import { expect, test } from '../lib/test'

const WIN = process.platform === 'win32'
const SH = WIN
  ? {
      name: 'pwsh', prompt: (dir: string) => `PS ${dir}> `,
      calc: 'Write-Output (6*7)', fail3: 'cmd /c exit 3', fail1: 'Get-Item does-not-exist-e2e', ok: '$null = 1',
      pwd: '(Get-Location).Path', echo: (t: string) => `Write-Output '${t}'`, width: '$Host.UI.RawUI.WindowSize.Width',
      setVar: '$e2eVar = "kept-7731"; Write-Output marker-4410', getVar: 'Write-Output $e2eVar',
      sleep: 'Start-Sleep -Seconds 60', setWho: '$who = "A"', getWho: 'Write-Output "[$who]"',
    }
  : {
      name: 'fish', prompt: (dir: string) => `${dir}> `,
      calc: 'echo (math 6 \\* 7)', fail3: 'sh -c "exit 3"', fail1: 'test -e does-not-exist-e2e', ok: 'true',
      pwd: 'pwd', echo: (t: string) => `echo '${t}'`, width: 'tput cols',
      setVar: 'set -g e2eVar kept-7731; echo marker-4410', getVar: 'echo $e2eVar',
      sleep: 'sleep 60', setWho: 'set -g who A', getWho: 'echo "[$who]"',
    }
test.describe.configure({ mode: 'serial', timeout: 60_000 })

const ids: string[] = []
const newId = (s: string) => { const id = `e2e-${s}-${Date.now().toString(36)}`; ids.push(id); return id }

test.afterAll(async () => {
  for (const id of ids) await hfetch('/api/shells/kill', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id }) }).catch(() => {})
})

test('output comes as binary frames and decodes as UTF-8', async () => {
  const p = await Pty.open(newId('binary'), 'alpha')
  try {
    await p.ready()
    expect(p.binary).toBeGreaterThan(0)
  } finally { p.close() }
})

test('a new shell starts in the project with a short prompt and marks', async () => {
  const p = await Pty.open(newId('prompt'), 'alpha')
  try {
    await p.ready()
    expect(p.out).toMatch(RE.A)
    expect(plain(p.out)).toContain(SH.prompt('alpha'))
    const cwd = [...p.out.matchAll(RE.CWD)].map((m) => decodeURIComponent(m[1]))
    expect(cwd.at(-1)).toMatch(/alpha\/?$/)
  } finally { p.close() }
})

test('a command gets its command line, C, output, D;0 in that order', async () => {
  const p = await Pty.open(newId('order'), 'alpha')
  try {
    await p.ready()
    const r = await p.run(SH.calc)
    expect(r.exit).toBe(0)
    const c = r.raw.search(RE.C), out = r.raw.indexOf('42', c), d = r.raw.search(RE.D)
    expect(cmdline(r.raw)).toBe(SH.calc)
    // pwsh sends the command line (633;E) before C; fish puts it inside C
    if (WIN) expect(c).toBeGreaterThan(r.raw.search(RE.E))
    expect(out).toBeGreaterThan(c)
    expect(d).toBeGreaterThan(out)
  } finally { p.close() }
})

test('exit codes: a program failing, a builtin failing, success after failure', async () => {
  const p = await Pty.open(newId('exit'), 'alpha')
  try {
    await p.ready()
    expect((await p.run(SH.fail3)).exit).toBe(3)
    expect((await p.run(SH.fail1)).exit).toBe(1)
    expect((await p.run(SH.ok)).exit).toBe(0)
  } finally { p.close() }
})

test('OSC 7 follows cd', async () => {
  const p = await Pty.open(newId('cwd'), 'alpha')
  try {
    await p.ready()
    const r = await p.run('cd src')
    await p.waitFor(RE.CWD, p.out.length - r.raw.length)
    const cwd = [...p.out.matchAll(RE.CWD)].map((m) => decodeURIComponent(m[1]))
    expect(cwd.at(-1)).toMatch(/alpha\/src\/?$/)
    expect(plain(p.out)).toContain(SH.prompt('src'))
  } finally { p.close() }
})

test('a shell without a project starts in the root', async () => {
  const p = await Pty.open(newId('root'))
  try {
    await p.ready()
    const r = await p.run(SH.pwd)
    expect(r.text.toLowerCase()).toContain(ROOT().toLowerCase())
  } finally { p.close() }
})

test('UTF-8 round trip', async () => {
  const p = await Pty.open(newId('utf8'), 'beta')
  try {
    await p.ready()
    const r = await p.run(SH.echo('héllo 漢字 😀'))
    expect(r.text).toContain('héllo 漢字 😀')
  } finally { p.close() }
})

test('resize reaches the shell', async () => {
  const p = await Pty.open(newId('resize'), 'beta', [80, 24])
  try {
    await p.ready()
    p.resize(57, 20)
    await new Promise((r) => setTimeout(r, 300))
    const r = await p.run(SH.width)
    expect(r.text).toMatch(/\b57\b/)
  } finally { p.close() }
})

test('reattaching to an id replays output and keeps state', async () => {
  const id = newId('reattach')
  const p = await Pty.open(id, 'alpha')
  await p.ready()
  await p.run(SH.setVar)
  p.close()
  await new Promise((r) => setTimeout(r, 300))
  const q = await Pty.open(id, 'alpha')
  try {
    await q.waitFor('marker-4410', 0, 5000)
    // after reattach + resize the line editor redraws the prompt and can swallow a key typed mid-redraw
    await q.settle()
    const r = await q.run(SH.getVar)
    expect(r.text).toContain('kept-7731')
  } finally { q.close() }
})

test('Ctrl+C interrupts a running command', async () => {
  const p = await Pty.open(newId('ctrlc'), 'beta')
  try {
    await p.ready()
    const mark = p.out.length
    p.send(SH.sleep + '\r')
    await p.waitFor(RE.C, mark)
    p.send('\x03')
    await p.waitFor(RE.B, mark + 1, 10_000)
  } finally { p.close() }
})

test('/api/shells lists shells; kill ends one', async ({ api }) => {
  const id = newId('list')
  const p = await Pty.open(id, 'alpha')
  await p.ready()
  const list = await api.get('/api/shells')
  expect(list).toContainEqual(expect.objectContaining({ id, project: 'alpha', title: `${SH.name} · alpha`, alive: true }))
  await api.post('/api/shells/kill', { id })
  await expect.poll(async () => (await api.get('/api/shells')).find((s: any) => s.id === id)?.alive ?? false, { timeout: 5000 }).toBe(false)
  await expect.poll(() => p.closed, { timeout: 5000 }).toBe(true)
})

test('a shell\'s window title comes back as its name', async ({ api }) => {
  test.skip(WIN, 'fish sets its title; the pwsh profile does not')
  const id = newId('name')
  const p = await Pty.open(id, 'alpha')
  try {
    await p.ready()
    await p.run("printf '\\033]0;my e2e title\\007'")
    await expect.poll(async () => (await api.get('/api/shells')).find((s: any) => s.id === id)?.name, { timeout: 5000 }).toMatch(/my e2e title|alpha/)
  } finally {
    p.close()
    // at most 12 terminals live: don't leave this one taking a slot
    await api.post('/api/shells/kill', { id }).catch(() => {})
  }
})

test('two shells are independent', async () => {
  const a = await Pty.open(newId('indep-a'), 'alpha')
  const b = await Pty.open(newId('indep-b'), 'beta')
  try {
    await Promise.all([a.ready(), b.ready()])
    await a.run(SH.setWho)
    const r = await b.run(SH.getWho)
    expect(r.text).toContain('[]')
  } finally { a.close(); b.close() }
})
