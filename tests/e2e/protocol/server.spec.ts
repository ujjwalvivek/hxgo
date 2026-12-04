// Static PWA serving and the Tailscale identity gate (server/src/main.rs).
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import WebSocket from 'ws'
import { startServer, waitUp } from '../lib/global-setup'
import { BASE, BIN, H, hfetch } from '../lib/env'
import { expect, test } from '../lib/test'

test.describe('static', () => {
  test('/ serves the app with no-cache', async () => {
    const r = await fetch(BASE() + '/')
    expect(r.status).toBe(200)
    expect(r.headers.get('content-type')).toContain('text/html')
    expect(r.headers.get('cache-control')).toContain('no-cache')
    const html = await r.text()
    expect(html).toMatch(/<meta[^>]+name="viewport"[^>]+width=device-width/)
    expect(html).toMatch(/<link[^>]+rel="manifest"/)
    expect(html).toMatch(/apple-mobile-web-app-capable|mobile-web-app-capable/)
  })

  test('unknown client routes fall back to index.html', async () => {
    const r = await fetch(BASE() + '/some/client/route')
    expect(r.status).toBe(200)
    expect(await r.text()).toContain('<html')
  })

  test('manifest is valid for install', async () => {
    const html = await (await fetch(BASE() + '/')).text()
    const href = html.match(/<link[^>]+rel="manifest"[^>]+href="([^"]+)"/)?.[1] ?? html.match(/href="([^"]+)"[^>]+rel="manifest"/)?.[1]
    expect(href).toBeTruthy()
    const m = await (await fetch(new URL(href!, BASE() + '/').toString())).json()
    expect(m.name ?? m.short_name).toMatch(/hxgo/i)
    expect(m.display).toMatch(/standalone|fullscreen/)
    expect(m.icons.some((i: any) => i.sizes?.includes('512'))).toBe(true)
    for (const i of m.icons) expect((await fetch(new URL(i.src, BASE() + '/').toString())).status).toBe(200)
  })

  test('unknown /api routes are JSON 404s, not the app', async () => {
    const r = await hfetch('/api/definitely-not-a-route')
    expect(r.status).toBe(404)
    expect(r.headers.get('content-type') ?? '').not.toContain('text/html')
  })
})

test.describe('request guard (CSRF / DNS rebinding)', () => {
  const wsStatus = (url: string, opts: WebSocket.ClientOptions) => new Promise<number>((r) => {
    const ws = new WebSocket(url, opts)
    ws.once('unexpected-response', (_q, res) => r(res.statusCode ?? 0))
    ws.once('open', () => { ws.close(); r(101) })
    ws.once('error', () => r(-1))
  })

  test('/api without X-Hxgo is refused', async () => {
    const r = await fetch(BASE() + '/api/projects')
    expect(r.status).toBeGreaterThanOrEqual(400)
    expect(r.status).toBeLessThan(500)
    expect((await hfetch('/api/projects')).status).toBe(200)
  })

  test('a foreign Host is refused (DNS rebinding)', async () => {
    const http = await import('node:http')
    const u = new URL(BASE())
    const status = await new Promise<number>((res, rej) => {
      http.get({ host: u.hostname, port: u.port, path: '/api/projects', headers: { ...H, host: 'evil.example.com' } }, (r) => { r.resume(); res(r.statusCode!) }).on('error', rej)
    })
    expect(status).toBeGreaterThanOrEqual(400)
  })

  test('a mismatched Origin or cross-site fetch is refused', async () => {
    expect((await hfetch('/api/projects', { headers: { origin: 'https://evil.example.com' } })).status).toBeGreaterThanOrEqual(400)
    expect((await hfetch('/api/projects', { headers: { 'sec-fetch-site': 'cross-site' } })).status).toBeGreaterThanOrEqual(400)
  })

  test('WebSocket upgrades need a matching Origin', async () => {
    const url = BASE().replace('http', 'ws') + '/ws/edit'
    expect(await wsStatus(url, {})).not.toBe(101)
    expect(await wsStatus(url, { origin: 'https://evil.example.com' })).not.toBe(101)
    expect(await wsStatus(url, { origin: BASE() })).toBe(101)
  })
})

test.describe('tailscale identity gate', () => {
  test.skip(() => !BIN(), 'needs the suite to start its own hxgo binary')
  test.describe.configure({ mode: 'serial' })

  let base = ''
  let tmp = ''
  const servers: ReturnType<typeof startServer>[] = []
  test.beforeAll(async () => {
    tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'hxgo-e2e-auth-'))
    const s = startServer(8798, tmp, { HXGO_DEV: '0' }, 'server-auth.log')
    servers.push(s)
    await waitUp(s.url, 30_000, s.proc)
    base = s.url
  })
  test.afterAll(async () => {
    for (const s of servers) s.proc.kill()
    await new Promise((r) => setTimeout(r, 300))
    fs.rmSync(tmp, { recursive: true, force: true })
  })

  test('no identity header: 401 everywhere', async () => {
    for (const p of ['/', '/api/projects', '/api/whoami']) expect((await fetch(base + p, { headers: H })).status, p).toBe(401)
    const ws = new WebSocket(base.replace('http', 'ws') + '/ws/edit', { origin: base })
    const code = await new Promise<number>((r) => { ws.once('unexpected-response', (_q, res) => r(res.statusCode ?? 0)); ws.once('open', () => r(101)) })
    expect(code).toBe(401)
  })

  test('identity header lets you in and whoami echoes it', async () => {
    const h = { ...H, 'tailscale-user-login': 'vivi@example.com', 'tailscale-user-name': 'Vivi' }
    expect((await fetch(base + '/api/projects', { headers: h })).status).toBe(200)
    expect(await (await fetch(base + '/api/whoami', { headers: h })).json()).toEqual({ login: 'vivi@example.com', name: 'Vivi' })
  })

  test('HXGO_ALLOW restricts logins (case-insensitive)', async () => {
    const s = startServer(8797, tmp, { HXGO_DEV: '0', HXGO_ALLOW: 'Vivi@Example.com, other@x.y' }, 'server-allow.log')
    servers.push(s)
    await waitUp(s.url, 30_000, s.proc)
    // the listener can reset the very first connections while it starts up: retry briefly
    const get = async (login: string) => {
      for (let i = 0; ; i++) {
        try { return (await fetch(s.url + '/api/projects', { headers: { ...H, 'tailscale-user-login': login } })).status }
        catch (e) { if (i >= 5) throw e; await new Promise((r) => setTimeout(r, 300)) }
      }
    }
    expect(await get('vivi@example.com')).toBe(200)
    expect(await get('intruder@evil.com')).toBe(403)
  })
})
