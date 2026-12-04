// /api/git (PROTOCOL.md §2). Read-only checks use alpha; anything that commits uses gamma,
// because the editor diff-gutter specs depend on alpha's working tree staying as the fixture made it.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import WebSocket from 'ws'
import { disk, REMOTES, writeDisk, wsBase, wsOpts } from '../lib/env'
import { git } from '../lib/fixtures'
import { expect, test } from '../lib/test'

test.describe.configure({ mode: 'serial' })

test('status of a dirty repo', async ({ api }) => {
  const g = await api.get('/api/git?project=alpha')
  expect(g).toMatchObject({ branch: 'main', upstream: 'origin/main', ahead: 0, behind: 0 })
  const main = g.files.find((f: any) => f.path === 'src/main.rs')
  expect(main).toEqual({ path: 'src/main.rs', status: 'M', staged: false, unstaged: true, add: 2, del: 1 })
  expect(g.files.find((f: any) => f.path === 'notes.txt')).toMatchObject({ status: 'A', staged: false })
  expect(g.files.some((f: any) => f.path.includes('ignored'))).toBe(false)
  expect(g.log.map((c: any) => c.subject)).toEqual(['second commit', 'init alpha'])
  expect(g.log[0].hash).toMatch(/^[0-9a-f]{7,40}$/)
  expect(typeof g.log[0].when).toBe('string')
  expect(g.log[0].when.length).toBeLessThanOrEqual(8)
})

test('diff of one file is unified diff text', async ({ api }) => {
  const d = await api.get('/api/git/diff?project=alpha&path=src/main.rs')
  expect(d.diff).toContain('@@')
  expect(d.diff).toContain('-    let path = "notes.txt";')
  expect(d.diff).toContain('+    let path = "notes.md";')
  expect(d.diff).toContain('+        // printed')
})

test('stage / unstage round trip, with a git_changed event', async ({ api }) => {
  const ev = new WebSocket(`${wsBase()}/ws/events`, wsOpts())
  const got: any[] = []
  ev.on('message', (d) => got.push(JSON.parse(d.toString())))
  await new Promise((r) => ev.once('open', r))
  try {
    await api.post('/api/git/stage', { project: 'alpha', paths: ['src/main.rs'] })
    let f = (await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'src/main.rs')
    expect(f).toMatchObject({ staged: true, unstaged: false, add: 2, del: 1 })
    await expect.poll(() => got.some((m) => m.t === 'git_changed' && m.project === 'alpha'), { timeout: 3000 }).toBe(true)
    await api.post('/api/git/unstage', { project: 'alpha', paths: ['src/main.rs'] })
    f = (await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'src/main.rs')
    expect(f).toMatchObject({ staged: false, unstaged: true })
  } finally {
    ev.close()
    git(disk('alpha'), 'reset', '-q')
  }
})

test('stage an untracked file and unstage it again', async ({ api }) => {
  await api.post('/api/git/stage', { project: 'alpha', paths: ['notes.txt'] })
  expect((await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'notes.txt').staged).toBe(true)
  await api.post('/api/git/unstage', { project: 'alpha', paths: ['notes.txt'] })
  expect((await api.get('/api/git?project=alpha')).files.find((x: any) => x.path === 'notes.txt')).toMatchObject({ status: 'A', staged: false })
})

test('commit, ahead count, push', async ({ api }) => {
  writeDisk('gamma/b.txt', 'bee\n')
  writeDisk('gamma/a.txt', 'one\nTWO\nthree\nfour\n')
  let g = await api.get('/api/git?project=gamma')
  expect(g.files.find((f: any) => f.path === 'a.txt')).toMatchObject({ status: 'M', add: 2, del: 1 })
  await api.post('/api/git/stage', { project: 'gamma', paths: ['b.txt', 'a.txt'] })
  const c = await api.post('/api/git/commit', { project: 'gamma', message: 'add b\n\nwith a body' })
  expect(c.hash).toMatch(/^[0-9a-f]{7,40}$/)
  g = await api.get('/api/git?project=gamma')
  expect(g.log[0]).toMatchObject({ subject: 'add b' })
  expect(c.hash.startsWith(g.log[0].hash) || g.log[0].hash.startsWith(c.hash)).toBe(true)
  expect(g.ahead).toBe(1)
  expect(g.files).toEqual([])
  const p = await api.post('/api/git/push', { project: 'gamma' })
  expect(p.ok).toBe(true)
  expect(typeof p.output).toBe('string')
  expect((await api.get('/api/git?project=gamma')).ahead).toBe(0)
  expect(git(path.join(REMOTES(), 'gamma.git'), 'log', '-1', '--format=%s')).toBe('add b')
})

test('fetch sees behind, pull brings it in', async ({ api }) => {
  const other = fs.mkdtempSync(path.join(os.tmpdir(), 'hxgo-e2e-clone-'))
  git(other, 'clone', '-q', path.join(REMOTES(), 'gamma.git'), 'c')
  const c = path.join(other, 'c')
  git(c, 'config', 'user.name', 'other'); git(c, 'config', 'user.email', 'o@hxgo.invalid'); git(c, 'config', 'commit.gpgsign', 'false')
  fs.writeFileSync(path.join(c, 'remote.txt'), 'from elsewhere\n')
  git(c, 'add', '-A'); git(c, 'commit', '-q', '-m', 'remote change'); git(c, 'push', '-q')
  const f = await api.post('/api/git/fetch', { project: 'gamma' })
  expect(f.ok).toBe(true)
  expect((await api.get('/api/git?project=gamma')).behind).toBe(1)
  const p = await api.post('/api/git/pull', { project: 'gamma' })
  expect(p.ok).toBe(true)
  const g = await api.get('/api/git?project=gamma')
  expect(g.behind).toBe(0)
  expect(g.log[0].subject).toBe('remote change')
  expect(fs.readFileSync(disk('gamma/remote.txt'), 'utf8')).toBe('from elsewhere\n')
  fs.rmSync(other, { recursive: true, force: true })
})

test('commit with nothing staged or no message is an error', async ({ api }) => {
  await api.fail('POST', '/api/git/commit', { project: 'gamma', message: 'nothing' })
  writeDisk('gamma/c.txt', 'c\n')
  await api.post('/api/git/stage', { project: 'gamma', paths: ['c.txt'] })
  await api.fail('POST', '/api/git/commit', { project: 'gamma', message: '' })
  await api.post('/api/git/unstage', { project: 'gamma', paths: ['c.txt'] })
})

test('git on a non-git or unknown project is an error', async ({ api }) => {
  await api.fail('GET', '/api/git?project=beta')
  await api.fail('GET', '/api/git?project=nope')
  await api.fail('POST', '/api/git/stage', { project: 'gamma', paths: ['../alpha/src/main.rs'] })
})

test('push failure comes back as an error, not a hang', async ({ api }) => {
  git(disk('gamma'), 'remote', 'set-url', 'origin', path.join(REMOTES(), 'missing.git'))
  writeDisk('gamma/d.txt', 'd\n')
  await api.post('/api/git/stage', { project: 'gamma', paths: ['d.txt'] })
  await api.post('/api/git/commit', { project: 'gamma', message: 'd' })
  try {
    const r = await api.raw('POST', '/api/git/push', { project: 'gamma' })
    const j = await r.json()
    expect(r.ok ? j.ok === false : typeof j.error === 'string').toBe(true)
  } finally {
    git(disk('gamma'), 'remote', 'set-url', 'origin', path.join(REMOTES(), 'gamma.git'))
  }
})
