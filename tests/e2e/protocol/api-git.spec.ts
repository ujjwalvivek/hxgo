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

test('discard: a changed file goes back to HEAD, a new one goes away, both leave a copy in the trash', async ({ api }) => {
  const g = disk('gamma')
  const tracked = 'a.txt'
  const before = fs.readFileSync(path.join(g, tracked), 'utf8')
  fs.writeFileSync(path.join(g, tracked), before + 'scribble\n')
  git(g, 'add', tracked) // staged and unstaged both go
  fs.writeFileSync(path.join(g, 'discard-new.txt'), 'brand new\n')
  git(g, 'add', 'discard-new.txt')
  const trash = path.join(g, '.hxgo-trash')
  await api.post('/api/git/discard', { project: 'gamma', paths: [tracked, 'discard-new.txt'] })
  expect(fs.readFileSync(path.join(g, tracked), 'utf8')).toBe(before)
  expect(fs.existsSync(path.join(g, 'discard-new.txt'))).toBe(false)
  const st = await api.get('/api/git?project=gamma')
  expect(st.files.filter((f: any) => f.path === tracked || f.path === 'discard-new.txt')).toEqual([])
  const copies = fs.readdirSync(trash)
  expect(copies.some((f) => f.endsWith('-a.txt') && fs.readFileSync(path.join(trash, f), 'utf8').endsWith('scribble\n'))).toBe(true)
  expect(copies.some((f) => f.endsWith('-discard-new.txt'))).toBe(true)
  // the trash ignores itself, so the repo stays clean
  expect(st.files.some((f: any) => f.path.startsWith('.hxgo-trash'))).toBe(false)
})

test('discard refuses the whole repository', async ({ api }) => {
  await expect(api.post('/api/git/discard', { project: 'gamma', paths: ['.'] })).rejects.toThrow(/files, not the whole repository/)
})

test('hunks: two changes in one file, stage one, then unstage it', async ({ api }) => {
  const g = disk('gamma')
  const f = path.join(g, 'hunks.txt')
  const base = Array.from({ length: 20 }, (_, i) => `line ${i + 1}`).join('\n') + '\n'
  fs.writeFileSync(f, base); git(g, 'add', 'hunks.txt'); git(g, 'commit', '-q', '-m', 'hunks base'); git(g, 'push', '-q') // ahead stays 0 for the specs after this one
  fs.writeFileSync(f, base.replace('line 2\n', 'line two\n').replace('line 19\n', 'line nineteen\n'))
  let h = await api.get('/api/git/hunks?project=gamma&path=hunks.txt')
  expect(h.unstaged).toHaveLength(2)
  expect(h.staged).toHaveLength(0)
  expect(h.unstaged[0].patch.startsWith('diff --git a/hunks.txt b/hunks.txt\n')).toBe(true)
  await api.post('/api/git/hunk', { project: 'gamma', patch: h.unstaged[1].patch, action: 'stage' })
  h = await api.get('/api/git/hunks?project=gamma&path=hunks.txt')
  expect(h.unstaged).toHaveLength(1)
  expect(h.staged).toHaveLength(1)
  expect(h.staged[0].lines).toContain('+line nineteen')
  await api.post('/api/git/hunk', { project: 'gamma', patch: h.staged[0].patch, action: 'unstage' })
  h = await api.get('/api/git/hunks?project=gamma&path=hunks.txt')
  expect(h.unstaged).toHaveLength(2)
  expect(h.staged).toHaveLength(0)
  await expect(api.post('/api/git/hunk', { project: 'gamma', patch: 'rm -rf /', action: 'stage' })).rejects.toThrow(/not a hunk/)
  git(g, 'checkout', '--', 'hunks.txt')
})

test('stash takes every change, untracked too; pop brings them back', async ({ api }) => {
  const g = disk('gamma')
  fs.writeFileSync(path.join(g, 'stash-new.txt'), 'new\n')
  await api.post('/api/git/stash', { project: 'gamma', action: 'push', message: 'e2e stash' })
  let st = await api.get('/api/git?project=gamma')
  expect(st.files).toEqual([])
  expect(st.stashes[0].subject).toContain('e2e stash')
  await api.post('/api/git/stash', { project: 'gamma', action: 'pop' })
  st = await api.get('/api/git?project=gamma')
  expect(st.files.map((f: any) => f.path)).toContain('stash-new.txt')
  expect(st.stashes).toEqual([])
  fs.rmSync(path.join(g, 'stash-new.txt'))
})

test('branches: create one from here, list it, switch back', async ({ api }) => {
  const name = `e2e-${Date.now().toString(36)}`
  await api.post('/api/git/checkout', { project: 'gamma', branch: name, create: true })
  let b = await api.get('/api/git/branches?project=gamma')
  expect(b.current).toBe(name)
  expect(b.local.map((x: any) => x.name)).toEqual(expect.arrayContaining([name, 'main']))
  await api.post('/api/git/checkout', { project: 'gamma', branch: 'main' })
  b = await api.get('/api/git/branches?project=gamma')
  expect(b.current).toBe('main')
  await expect(api.post('/api/git/checkout', { project: 'gamma', branch: 'bad..name', create: true })).rejects.toThrow(/not a valid branch name/)
  git(disk('gamma'), 'branch', '-q', '-D', name)
})

test('show: a commit\'s message, author and files, and one file\'s diff in it', async ({ api }) => {
  const log = (await api.get('/api/git?project=alpha')).log
  // the fixture's second commit is empty: take the first, which added the files
  const c = await api.get(`/api/git/show?project=alpha&hash=${log[1].hash}`)
  expect(c.subject).toBe('init alpha')
  expect(c.hash).toMatch(/^[0-9a-f]{40}$/)
  expect(typeof c.author).toBe('string')
  expect(c.files.length).toBeGreaterThan(0)
  const f = c.files[0]
  expect(f).toMatchObject({ path: expect.any(String), status: expect.stringMatching(/^[AMDR]$/) })
  const d = await api.get(`/api/git/show?project=alpha&hash=${c.hash}&path=${encodeURIComponent(f.path)}`)
  expect(d.diff).toContain(`b/${f.path}`)
  await expect(api.get('/api/git/show?project=alpha&hash=zz;rm')).rejects.toThrow(/hex/)
})

test('amend folds changes into the last commit; undo takes an unpushed commit back, keeping its changes', async ({ api }) => {
  const g = disk('gamma')
  fs.writeFileSync(path.join(g, 'amend.txt'), 'one\n'); git(g, 'add', 'amend.txt')
  await api.post('/api/git/commit', { project: 'gamma', message: 'add amend.txt' })
  fs.writeFileSync(path.join(g, 'amend2.txt'), 'two\n'); git(g, 'add', 'amend2.txt')
  await api.post('/api/git/commit', { project: 'gamma', amend: true })
  let st = await api.get('/api/git?project=gamma')
  expect(st.log[0].subject).toBe('add amend.txt')
  expect(st.files).toEqual([])
  await api.post('/api/git/commit', { project: 'gamma', amend: true, message: 'add two files' })
  st = await api.get('/api/git?project=gamma')
  expect(st.log[0].subject).toBe('add two files')
  const u = await api.post('/api/git/undo', { project: 'gamma' })
  expect(u.subject).toBe('add two files')
  st = await api.get('/api/git?project=gamma')
  expect(st.files.filter((f: any) => f.staged).map((f: any) => f.path).sort()).toEqual(['amend.txt', 'amend2.txt'])
  expect(st.ahead).toBe(0)
  // nothing unpushed now (or only the first commit left): undo refuses
  await expect(api.post('/api/git/undo', { project: 'gamma' })).rejects.toThrow(/already pushed|first commit/)
  git(g, 'reset', '-q'); fs.rmSync(path.join(g, 'amend.txt')); fs.rmSync(path.join(g, 'amend2.txt'))
})

test('blame: who last changed a line, and null for an uncommitted one', async ({ api }) => {
  const b = await api.get('/api/git/blame?project=alpha&path=src/lib.rs&line=1')
  expect(b.blame).toMatchObject({ summary: 'init alpha', author: expect.any(String), when: expect.any(String), hash: expect.stringMatching(/^[0-9a-f]{12}$/) })
  const n = await api.get('/api/git/blame?project=alpha&path=notes.txt&line=1')
  expect(n.blame).toBeNull()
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
