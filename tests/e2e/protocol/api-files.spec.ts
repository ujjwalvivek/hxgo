// /api projects, tree, find, file operations (PROTOCOL.md §2).
import fs from 'node:fs'
import path from 'node:path'
import { disk, ROOT } from '../lib/env'
import { expect, test } from '../lib/test'

type Node = { name: string; path: string; dir: boolean; git: string | null; children?: Node[] }
const flat = (n: Node): Node[] => [n, ...(n.children ?? []).flatMap(flat)]
const find = (n: Node, p: string) => flat(n).find((x) => x.path === p)
const uniq = (s: string) => `${s}-${Date.now().toString(36)}`

test.describe('projects', () => {
  test('lists projects under the root, most recent first', async ({ api }) => {
    const r = await api.get('/api/projects')
    expect(path.resolve(r.root).toLowerCase()).toBe(path.resolve(ROOT()).toLowerCase())
    const names = r.projects.map((p: any) => p.name)
    expect(names).toEqual(expect.arrayContaining(['alpha', 'beta', 'gamma']))
    expect(r.projects.find((p: any) => p.name === 'alpha')).toMatchObject({ git: true, modified: expect.any(Number) })
    expect(r.projects.find((p: any) => p.name === 'beta').git).toBe(false)
    const mods = r.projects.map((p: any) => p.modified)
    for (let i = 1; i < mods.length; i++) expect(mods[i]).toBeLessThanOrEqual(mods[i - 1])
  })

  test('creates a project with git init', async ({ api }) => {
    const name = uniq('e2e-new')
    const p = await api.post('/api/projects', { name, git: true })
    expect(p).toMatchObject({ name, git: true })
    expect(fs.existsSync(path.join(ROOT(), name, '.git'))).toBe(true)
    const list = await api.get('/api/projects')
    expect(list.projects[0].name).toBe(name)
  })

  test('creates a project without git', async ({ api }) => {
    const name = uniq('e2e-plain')
    await api.post('/api/projects', { name, git: false })
    expect(fs.existsSync(path.join(ROOT(), name))).toBe(true)
    expect(fs.existsSync(path.join(ROOT(), name, '.git'))).toBe(false)
  })

  test('rejects bad project names', async ({ api }) => {
    for (const name of ['', '../evil', 'a/b', 'a\\b', '.hidden', 'C:evil']) await api.fail('POST', '/api/projects', { name, git: false })
    expect(fs.existsSync(path.join(ROOT(), '..', 'evil'))).toBe(false)
  })
})

test.describe('tree', () => {
  test('nested tree with paths, dirs and git markers', async ({ api }) => {
    const t: Node = await api.get('/api/tree?project=alpha')
    expect(t).toMatchObject({ name: 'alpha', path: 'alpha', dir: true, git: 'M' })
    expect(find(t, 'alpha/src')).toMatchObject({ dir: true, git: 'M' })
    expect(find(t, 'alpha/src/main.rs')).toMatchObject({ name: 'main.rs', dir: false, git: 'M' })
    expect(find(t, 'alpha/src/lib.rs')!.git).toBeNull()
    expect(find(t, 'alpha/Cargo.toml')).toMatchObject({ dir: false, git: null })
    expect(find(t, 'alpha/notes.txt')!.git).toBe('A')
  })

  test('hides .git, target, node_modules and gitignored paths', async ({ api }) => {
    const t: Node = await api.get('/api/tree?project=alpha')
    const paths = flat(t).map((n) => n.path)
    for (const hidden of ['alpha/.git', 'alpha/target', 'alpha/node_modules', 'alpha/ignored']) expect(paths).not.toContain(hidden)
    expect(paths.some((p) => p.includes('mangosteen'))).toBe(false)
  })

  test('non-git project has null markers everywhere', async ({ api }) => {
    const t: Node = await api.get('/api/tree?project=beta')
    expect(find(t, 'beta/deep/a/b/c.txt')).toMatchObject({ dir: false })
    expect(flat(t).every((n) => n.git === null)).toBe(true)
  })

  test('unknown project is an error', async ({ api }) => {
    await api.fail('GET', '/api/tree?project=does-not-exist')
    await api.fail('GET', '/api/tree?project=..')
  })
})

test.describe('find', () => {
  test('fuzzy finds within a project with match indices', async ({ api }) => {
    const r = await api.get('/api/find?q=mai&project=alpha&limit=50')
    expect(r.items[0].path).toBe('alpha/src/main.rs')
    const it = r.items[0]
    expect(typeof it.score).toBe('number')
    expect(it.indices).toHaveLength(3)
    expect(it.indices.map((i: number) => it.path[i].toLowerCase()).join('')).toBe('mai')
    for (let i = 1; i < r.items.length; i++) expect(r.items[i].score).toBeLessThanOrEqual(r.items[i - 1].score)
  })

  test('never returns ignored files', async ({ api }) => {
    const r = await api.get('/api/find?q=mangosteen&project=alpha')
    expect(r.items).toEqual([])
  })

  test('without a project searches all projects and project names', async ({ api }) => {
    const r = await api.get('/api/find?q=c.txt')
    expect(r.items.map((i: any) => i.path)).toContain('beta/deep/a/b/c.txt')
    const g = await api.get('/api/find?q=gamma')
    expect(g.items.some((i: any) => i.path === 'gamma')).toBe(true)
  })

  test('limit is respected', async ({ api }) => {
    const r = await api.get('/api/find?q=t&limit=2')
    expect(r.items.length).toBeLessThanOrEqual(2)
  })

  test('empty query does not error', async ({ api }) => {
    const r = await api.get('/api/find?q=&project=alpha')
    expect(Array.isArray(r.items)).toBe(true)
  })
})

test.describe('file operations', () => {
  test('create file makes parents; mkdir; rename; delete goes to .hxgo-trash', async ({ api }) => {
    const base = `beta/${uniq('ops')}`
    await api.post('/api/file', { path: `${base}/x/y/new.rs` })
    expect(fs.readFileSync(disk(`${base}/x/y/new.rs`), 'utf8')).toBe('')
    await api.post('/api/mkdir', { path: `${base}/empty/dir` })
    expect(fs.statSync(disk(`${base}/empty/dir`)).isDirectory()).toBe(true)
    await api.post('/api/rename', { from: `${base}/x/y/new.rs`, to: `${base}/x/renamed.rs` })
    expect(fs.existsSync(disk(`${base}/x/y/new.rs`))).toBe(false)
    expect(fs.existsSync(disk(`${base}/x/renamed.rs`))).toBe(true)
    fs.writeFileSync(disk(`${base}/x/renamed.rs`), 'keep me')
    await api.post('/api/delete', { path: `${base}/x/renamed.rs` })
    expect(fs.existsSync(disk(`${base}/x/renamed.rs`))).toBe(false)
    const trash = path.join(ROOT(), 'beta', '.hxgo-trash')
    const all = fs.readdirSync(trash, { recursive: true }).map(String)
    const hit = all.find((f) => f.endsWith('renamed.rs'))
    expect(hit, `trash has ${all.join(', ')}`).toBeTruthy()
    expect(fs.readFileSync(path.join(trash, hit!), 'utf8')).toBe('keep me')
  })

  test('deleting a folder also goes to trash', async ({ api }) => {
    const base = `beta/${uniq('deldir')}`
    await api.post('/api/file', { path: `${base}/inner/f.txt` })
    await api.post('/api/delete', { path: base })
    expect(fs.existsSync(disk(base))).toBe(false)
  })

  test('trash is hidden from tree and find', async ({ api }) => {
    const t: Node = await api.get('/api/tree?project=beta')
    expect(flat(t).some((n) => n.path.includes('.hxgo-trash'))).toBe(false)
    const r = await api.get('/api/find?q=renamed&project=beta')
    expect(r.items.some((i: any) => i.path.includes('.hxgo-trash'))).toBe(false)
  })

  test('create over an existing file does not truncate it', async ({ api }) => {
    const p = `beta/${uniq('exists')}.txt`
    fs.writeFileSync(disk(p), 'precious')
    const r = await api.raw('POST', '/api/file', { path: p })
    expect(fs.readFileSync(disk(p), 'utf8')).toBe('precious')
    if (!r.ok) expect((await r.json()).error).toEqual(expect.any(String))
  })

  test('paths that escape the root are refused', async ({ api }) => {
    const outside = path.join(ROOT(), '..', 'hxgo-escape.txt')
    await api.fail('POST', '/api/file', { path: '../hxgo-escape.txt' })
    await api.fail('POST', '/api/file', { path: 'beta/../../hxgo-escape.txt' })
    await api.fail('POST', '/api/mkdir', { path: '../hxgo-escape-dir' })
    await api.fail('POST', '/api/rename', { from: 'beta/hello.txt', to: '../hxgo-escape.txt' })
    await api.fail('POST', '/api/delete', { path: '../' })
    await api.fail('POST', '/api/delete', { path: 'beta/../..' })
    expect(fs.existsSync(outside)).toBe(false)
    expect(fs.existsSync(disk('beta/hello.txt'))).toBe(true)
  })

  test('deleting a whole project root via the API is refused or trashed, never lost', async ({ api }) => {
    const name = uniq('e2e-victim')
    await api.post('/api/projects', { name, git: false })
    fs.writeFileSync(path.join(ROOT(), name, 'f.txt'), 'x')
    const r = await api.raw('POST', '/api/delete', { path: name })
    if (r.ok) {
      const trash = fs.readdirSync(ROOT(), { recursive: true }).map(String).filter((f) => f.includes('.hxgo-trash') && f.endsWith('f.txt'))
      expect(trash.length).toBeGreaterThan(0)
    } else expect(fs.existsSync(path.join(ROOT(), name, 'f.txt'))).toBe(true)
  })
})
