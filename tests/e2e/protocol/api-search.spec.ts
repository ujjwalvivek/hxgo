// /api/grep (text inside files, ripgrep) and /api/raw (a file's bytes, for the image viewer).
import { hfetch, writeDisk } from '../lib/env'
import { expect, test } from '../lib/test'

const uniq = (s: string) => `${s}${Date.now().toString(36)}`

test.describe('grep', () => {
  test('finds a line in one project, with the line, column and match ranges', async ({ api }) => {
    const word = uniq('needle')
    writeDisk('beta/t/grep-a.txt', `first line\n    héllo ${word} there\n`)
    const r = await api.get(`/api/grep?q=${word}&project=beta`)
    const hit = r.items.find((i: any) => i.path === 'beta/t/grep-a.txt')
    expect(hit).toMatchObject({ line: 1, text: `    héllo ${word} there` })
    // UTF-16 columns: "    héllo " is 10 units
    expect(hit.col).toBe(10)
    expect(hit.ranges).toEqual([[10, 10 + word.length]])
    expect(r.truncated).toBe(false)
  })

  test('without a project it searches every project; a project scope keeps others out', async ({ api }) => {
    const word = uniq('scoped')
    writeDisk('beta/t/grep-b.txt', `${word}\n`)
    writeDisk('e2e-grep/grep-b.txt', `${word}\n`) // a project of its own: gamma must stay clean for the git specs
    const all = await api.get(`/api/grep?q=${word}`)
    expect(all.items.map((i: any) => i.path).sort()).toEqual(['beta/t/grep-b.txt', 'e2e-grep/grep-b.txt'])
    const one = await api.get(`/api/grep?q=${word}&project=beta`)
    expect(one.items.map((i: any) => i.path)).toEqual(['beta/t/grep-b.txt'])
  })

  test('smart case, a regex, and text that is no valid regex is searched as plain text', async ({ api }) => {
    const w = uniq('Mixed')
    writeDisk('beta/t/grep-c.txt', `${w}\n${w.toLowerCase()}\nfn call(a[0]\n`)
    expect((await api.get(`/api/grep?q=${w.toLowerCase()}&project=beta`)).items.length).toBe(2)
    expect((await api.get(`/api/grep?q=${w}&project=beta`)).items.length).toBe(1)
    expect((await api.get(`/api/grep?q=${encodeURIComponent(w.slice(0, 5) + '.*' + w.slice(-3))}&project=beta`)).items.length).toBe(1)
    const lit = await api.get(`/api/grep?q=${encodeURIComponent('call(a[0')}&project=beta`)
    expect(lit.literal).toBe(true)
    expect(lit.items.map((i: any) => i.line)).toEqual([2])
  })

  test('an empty query finds nothing and an unknown project is a 404', async ({ api }) => {
    expect((await api.get('/api/grep?q=%20')).items).toEqual([])
    const r = await hfetch('/api/grep?q=x&project=nope-e2e')
    expect(r.status).toBe(404)
  })
})

test.describe('raw', () => {
  test('serves an image with its type and a sandboxing policy', async () => {
    // a 1x1 PNG
    const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg==', 'base64')
    const fs = await import('node:fs')
    const { disk } = await import('../lib/env')
    fs.mkdirSync(disk('beta/t'), { recursive: true })
    fs.writeFileSync(disk('beta/t/dot.png'), png)
    const r = await hfetch('/api/raw?path=beta/t/dot.png')
    expect(r.status).toBe(200)
    expect(r.headers.get('content-type')).toBe('image/png')
    expect(r.headers.get('content-security-policy')).toContain('sandbox')
    expect(Buffer.from(await r.arrayBuffer()).equals(png)).toBe(true)
  })

  test('refuses paths outside the root and missing files', async () => {
    expect((await hfetch('/api/raw?path=../etc/passwd')).status).toBe(400)
    expect((await hfetch('/api/raw?path=beta/t/missing-e2e.png')).status).toBe(404)
  })
})

test.describe('upload', () => {
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYPj/HwADAgH/eL7LsgAAAABJRU5ErkJggg==', 'base64')
  const post = (q: string, body: Buffer) => hfetch('/api/upload?' + q, { method: 'POST', headers: { 'content-type': 'application/octet-stream' }, body })

  test('into a project folder, never overwriting, with the name cleaned', async () => {
    const a = await (await post('name=My%20Photo.png&to=beta/t', png)).json()
    const b = await (await post('name=My%20Photo.png&to=beta/t', png)).json()
    expect(a.wire).toMatch(/^beta\/t\/My-Photo(-\d+)?\.png$/)
    expect(b.wire).not.toBe(a.wire)
    const fs = await import('node:fs')
    const { disk } = await import('../lib/env')
    expect(fs.readFileSync(disk(b.wire)).equals(png)).toBe(true)
  })

  test('without a folder it lands in the uploads folder outside the projects, for the agents', async () => {
    const r = await (await post('name=shot.png', png)).json()
    expect(r.path).toMatch(/uploads\/\d+-shot\.png$/)
    const fs = await import('node:fs')
    expect(fs.readFileSync(r.path).equals(png)).toBe(true)
  })

  test('refuses an empty body and a folder outside the root', async () => {
    expect((await post('name=x.png', Buffer.alloc(0))).status).toBe(400)
    expect((await post('name=x.png&to=../outside', png)).status).toBe(400)
  })
})

test.describe('stats', () => {
  test('scc stats for a project and for a folder in one; a missing folder is an error', async ({ api }) => {
    const p = await api.get('/api/stats?path=alpha')
    expect(p.code).toBeGreaterThan(0)
    expect(p.langs.map((l: any) => l.name)).toContain('Rust')
    expect(p).toMatchObject({ files: expect.any(Number), cost: expect.any(Number), llmCost: expect.any(Number), llmSeconds: expect.any(Number) })
    const f = await api.get('/api/stats?path=alpha/src')
    expect(f.code).toBeLessThanOrEqual(p.code)
    await expect(api.get('/api/stats?path=alpha/nope')).rejects.toThrow(/not a folder|not found|400|404/)
  })
})
