import { test as base, expect } from '@playwright/test'
import { Edit } from './edit'
import { BASE, H } from './env'

export { expect }

/** `ed`: a connected /ws/edit client, closed after the test. `api`: JSON helper for /api. */
export const test = base.extend<{ ed: Edit; api: Api }>({
  ed: async ({}, use) => {
    const e = await Edit.open()
    await use(e)
    // leave insert mode so the next test starts from normal mode
    try { await e.cmd('normal_mode') } catch {}
    e.close()
  },
  api: async ({}, use) => use(new Api()),
})

export class Api {
  async raw(method: string, path: string, body?: unknown, headers: Record<string, string> = {}) {
    return fetch(BASE() + path, {
      method,
      headers: { ...H, ...(body === undefined ? {} : { 'content-type': 'application/json' }), ...headers },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  }
  /** Request that must succeed; returns parsed JSON. */
  async ok<T = any>(method: string, path: string, body?: unknown): Promise<T> {
    const r = await this.raw(method, path, body)
    const t = await r.text()
    if (!r.ok) throw new Error(`${method} ${path} -> ${r.status} ${t}`)
    return (t ? JSON.parse(t) : null) as T
  }
  get<T = any>(path: string) { return this.ok<T>('GET', path) }
  post<T = any>(path: string, body: unknown) { return this.ok<T>('POST', path, body) }
  /** Request that must fail with non-2xx and an {"error": "..."} body. Returns status + error. */
  async fail(method: string, path: string, body?: unknown) {
    const r = await this.raw(method, path, body)
    const t = await r.text()
    expect(r.ok, `${method} ${path} should fail but got ${r.status} ${t}`).toBe(false)
    let j: any
    try { j = JSON.parse(t) } catch { throw new Error(`${method} ${path}: error body is not JSON: ${t}`) }
    expect(typeof j.error, `error body ${t}`).toBe('string')
    return { status: r.status, error: j.error as string }
  }
}
