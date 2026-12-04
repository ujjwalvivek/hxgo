// Persistent pwsh shells over ConPTY with OSC 133 command marks (PROTOCOL.md §3).
import { hfetch, ROOT } from '../lib/env'
import { plain, Pty, RE } from '../lib/pty'
import { expect, test } from '../lib/test'

test.skip(process.platform !== 'win32', 'shells are pwsh over ConPTY: Windows only')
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
    expect(plain(p.out)).toContain('PS alpha> ')
    const cwd = [...p.out.matchAll(RE.CWD)].map((m) => decodeURIComponent(m[1]))
    expect(cwd.at(-1)).toMatch(/alpha\/?$/)
  } finally { p.close() }
})

test('a command gets E, C, output, D;0 in that order', async () => {
  const p = await Pty.open(newId('order'), 'alpha')
  try {
    await p.ready()
    const r = await p.run('Write-Output (6*7)')
    expect(r.exit).toBe(0)
    const e = r.raw.search(RE.E), c = r.raw.search(RE.C), out = r.raw.indexOf('42', c), d = r.raw.search(RE.D)
    expect(e).toBeGreaterThanOrEqual(0)
    expect([...r.raw.matchAll(RE.E)][0][1]).toBe('Write-Output (6*7)')
    expect(c).toBeGreaterThan(e)
    expect(out).toBeGreaterThan(c)
    expect(d).toBeGreaterThan(out)
  } finally { p.close() }
})

test('exit codes: native failure, cmdlet failure, success after failure', async () => {
  const p = await Pty.open(newId('exit'), 'alpha')
  try {
    await p.ready()
    expect((await p.run('cmd /c exit 3')).exit).toBe(3)
    expect((await p.run('Get-Item does-not-exist-e2e')).exit).toBe(1)
    expect((await p.run('$null = 1')).exit).toBe(0)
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
    expect(plain(p.out)).toContain('PS src> ')
  } finally { p.close() }
})

test('a shell without a project starts in the root', async () => {
  const p = await Pty.open(newId('root'))
  try {
    await p.ready()
    const r = await p.run('(Get-Location).Path')
    expect(r.text.toLowerCase()).toContain(ROOT().toLowerCase())
  } finally { p.close() }
})

test('UTF-8 round trip', async () => {
  const p = await Pty.open(newId('utf8'), 'beta')
  try {
    await p.ready()
    const r = await p.run("Write-Output 'héllo 漢字 😀'")
    expect(r.text).toContain('héllo 漢字 😀')
  } finally { p.close() }
})

test('resize reaches the shell', async () => {
  const p = await Pty.open(newId('resize'), 'beta', [80, 24])
  try {
    await p.ready()
    p.resize(57, 20)
    await new Promise((r) => setTimeout(r, 300))
    const r = await p.run('$Host.UI.RawUI.WindowSize.Width')
    expect(r.text).toMatch(/\b57\b/)
  } finally { p.close() }
})

test('reattaching to an id replays output and keeps state', async () => {
  const id = newId('reattach')
  const p = await Pty.open(id, 'alpha')
  await p.ready()
  await p.run('$e2eVar = "kept-7731"; Write-Output marker-4410')
  p.close()
  await new Promise((r) => setTimeout(r, 300))
  const q = await Pty.open(id, 'alpha')
  try {
    await q.waitFor('marker-4410', 0, 5000)
    // after reattach + resize PSReadLine redraws the prompt and can swallow a key typed mid-redraw
    await q.settle()
    const r = await q.run('Write-Output $e2eVar')
    expect(r.text).toContain('kept-7731')
  } finally { q.close() }
})

test('Ctrl+C interrupts a running command', async () => {
  const p = await Pty.open(newId('ctrlc'), 'beta')
  try {
    await p.ready()
    const mark = p.out.length
    p.send('Start-Sleep -Seconds 60\r')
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
  expect(list).toContainEqual(expect.objectContaining({ id, project: 'alpha', title: 'pwsh · alpha', alive: true }))
  await api.post('/api/shells/kill', { id })
  await expect.poll(async () => (await api.get('/api/shells')).find((s: any) => s.id === id)?.alive ?? false, { timeout: 5000 }).toBe(false)
  await expect.poll(() => p.closed, { timeout: 5000 }).toBe(true)
})

test('two shells are independent', async () => {
  const a = await Pty.open(newId('indep-a'), 'alpha')
  const b = await Pty.open(newId('indep-b'), 'beta')
  try {
    await Promise.all([a.ready(), b.ready()])
    await a.run('$who = "A"')
    const r = await b.run('Write-Output "[$who]"')
    expect(r.text).toContain('[]')
  } finally { a.close(); b.close() }
})
