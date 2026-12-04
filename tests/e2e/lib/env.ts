import fs from 'node:fs'
import path from 'node:path'

/** http://127.0.0.1:PORT of the server under test (set by global-setup). */
export const BASE = () => must('HXGO_E2E_URL')
/** The HXGO_ROOT the server was started with; tests read and write fixture files here directly. */
export const ROOT = () => must('HXGO_E2E_ROOT')
/** Folder holding bare git remotes for the fixture repos. */
export const REMOTES = () => must('HXGO_E2E_REMOTES')
/** Path to the hxgo binary, when global-setup started it (empty when testing an external server). */
export const BIN = () => process.env.HXGO_E2E_BIN ?? ''

function must(k: string) {
  const v = process.env[k]
  if (!v) throw new Error(`${k} is not set; run through playwright so global-setup runs`)
  return v
}

export const wsBase = () => BASE().replace(/^http/, 'ws')
/** The server's CSRF guard wants this on every /api and /agent request. */
export const H = { 'x-hxgo': '1' } as const
/** WebSocket upgrades must carry an Origin that matches Host. */
export const wsOpts = () => ({ origin: BASE() })
/** fetch with the guard header. */
export const hfetch = (path: string, init: RequestInit = {}) =>
  fetch(BASE() + path, { ...init, headers: { ...H, ...(init.headers as Record<string, string> | undefined) } })

/** Absolute disk path for a wire path like "beta/t/x.txt". */
export const disk = (wire: string) => path.join(ROOT(), ...wire.split('/'))
export const readDisk = (wire: string) => fs.readFileSync(disk(wire), 'utf8')
export const writeDisk = (wire: string, text: string) => {
  fs.mkdirSync(path.dirname(disk(wire)), { recursive: true })
  fs.writeFileSync(disk(wire), text)
}

let n = 0
/** Fresh scratch file under beta/t/ (no git). Returns its wire path. */
export function scratch(name: string, text: string) {
  const wire = `beta/t/${Date.now().toString(36)}-${n++}-${name}`
  writeDisk(wire, text)
  return wire
}

/** A program is on PATH (opencode, rust-analyzer): tests that need one skip without it. */
export function onPath(bin: string) {
  const exts = process.platform === 'win32' ? ['.exe', '.cmd', '.bat', ''] : ['']
  return (process.env.PATH ?? '').split(path.delimiter).some((d) => d && exts.some((e) => fs.existsSync(path.join(d, bin + e))))
}

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))
