// Starts hxgo against a throwaway HXGO_ROOT full of fixture projects, or points the suite at a
// server you already started (HXGO_E2E_URL + HXGO_E2E_ROOT; fixtures are (re)built inside that root).
import { spawn, type ChildProcess } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { makeFixtures } from './fixtures'

const REPO = path.resolve(import.meta.dirname, '..', '..', '..')
const exe = process.platform === 'win32' ? 'hxgo.exe' : 'hxgo'

export function findBinary() {
  if (process.env.HXGO_BIN) return process.env.HXGO_BIN
  for (const p of ['release', 'debug']) {
    const f = path.join(REPO, 'server', 'target', p, exe)
    if (fs.existsSync(f)) return f
  }
  throw new Error(`no hxgo binary: build it (./run.ps1 or cargo build --release) or set HXGO_BIN / HXGO_E2E_URL`)
}

export async function waitUp(url: string, ms = 30_000, proc?: ChildProcess) {
  const end = Date.now() + ms
  while (Date.now() < end) {
    if (proc && proc.exitCode !== null) throw new Error(`hxgo exited with ${proc.exitCode}; see tests/e2e/.state/server.log`)
    try {
      const r = await fetch(url + '/api/whoami', { headers: { 'x-hxgo': '1' } })
      if (r.status < 500) return
    } catch {}
    await new Promise((r) => setTimeout(r, 200))
  }
  throw new Error(`hxgo did not come up at ${url}`)
}

/** Spawn an hxgo with the given env on top of the suite defaults. Used by global setup and the auth spec. */
export function startServer(port: number, root: string, extra: Record<string, string> = {}, logName = 'server.log') {
  const bin = findBinary()
  // hxgo keeps saved state (terminals to restore, UI state) in HXGO_DATA: never let tests touch the real one
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'hxgo-e2e-data-'))
  const state = path.join(REPO, 'tests', 'e2e', '.state')
  fs.mkdirSync(state, { recursive: true })
  const log = fs.openSync(path.join(state, logName), 'w')
  const proc = spawn(bin, [], {
    cwd: REPO,
    env: {
      ...process.env,
      HXGO_ROOT: root,
      HXGO_PORT: String(port),
      HXGO_DEV: '1',
      HXGO_WEB: process.env.HXGO_WEB ?? path.join(REPO, 'web', 'dist'),
      HXGO_RUNTIME: process.env.HXGO_RUNTIME ?? path.join(REPO, 'server', 'runtime'),
      HXGO_OPENCODE_PORT: process.env.HXGO_OPENCODE_PORT ?? '4199',
      HXGO_DATA: data,
      RUST_LOG: process.env.RUST_LOG ?? 'info',
      ...extra,
    },
    stdio: ['ignore', log, log],
    windowsHide: true,
  })
  return { proc, bin, url: `http://127.0.0.1:${port}` }
}

export default async function globalSetup() {
  if (process.env.HXGO_E2E_URL) {
    const root = process.env.HXGO_E2E_ROOT
    if (!root) throw new Error('HXGO_E2E_URL needs HXGO_E2E_ROOT (the HXGO_ROOT that server was started with)')
    const remotes = process.env.HXGO_E2E_REMOTES ?? path.join(os.tmpdir(), 'hxgo-e2e-remotes')
    makeFixtures(root, remotes)
    process.env.HXGO_E2E_REMOTES = remotes
    await waitUp(process.env.HXGO_E2E_URL)
    return
  }

  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'hxgo-e2e-'))
  const root = path.join(base, 'projects')
  const remotes = path.join(base, 'remotes')
  fs.mkdirSync(root, { recursive: true })
  makeFixtures(root, remotes)

  const port = Number(process.env.HXGO_E2E_PORT ?? 8799)
  const { proc, bin, url } = startServer(port, root)
  await waitUp(url, 30_000, proc)

  process.env.HXGO_E2E_URL = url
  process.env.HXGO_E2E_ROOT = fs.realpathSync(root)
  process.env.HXGO_E2E_REMOTES = remotes
  process.env.HXGO_E2E_BIN = bin

  return async () => {
    proc.kill()
    if (!process.env.HXGO_E2E_KEEP) {
      await new Promise((r) => setTimeout(r, 500))
      fs.rmSync(base, { recursive: true, force: true, maxRetries: 5 })
    } else console.log(`kept fixtures at ${base}`)
  }
}
