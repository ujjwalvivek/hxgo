// Client for GET /ws/pty (PROTOCOL.md §3) that understands the OSC 133 / 633 / 7 marks, from
// fish (Linux) or pwsh (Windows).
import WebSocket from 'ws'
import { wsBase, wsOpts } from './env'

const ST = '(?:\\x1b\\\\|\\x07)'
export const RE = {
  // fish adds parameters (A;click_events=1, C;cmdline_url=...); pwsh sends the bare marks
  A: new RegExp(`\\x1b\\]133;A(?:;[^\\x07\\x1b]*)?${ST}`, 'g'),
  B: new RegExp(`\\x1b\\]133;B${ST}`, 'g'),
  C: new RegExp(`\\x1b\\]133;C(?:;[^\\x07\\x1b]*)?${ST}`, 'g'),
  /** fish's command line, inside its C mark */
  CMDLINE: new RegExp(`\\x1b\\]133;C;cmdline_url=([^\\x07\\x1b;]*)${ST}`, 'g'),
  D: new RegExp(`\\x1b\\]133;D(?:;(-?\\d+))?${ST}`, 'g'),
  E: new RegExp(`\\x1b\\]633;E;([^\\x07\\x1b]*)${ST}`, 'g'),
  CWD: new RegExp(`\\x1b\\]7;file://([^\\x07\\x1b]*)${ST}`, 'g'),
}

/** Strip escape sequences so plain-text assertions are easy. */
export const plain = (s: string) =>
  s.replace(/\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g, '').replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '').replace(/\x1b[@-_]/g, '')

export class Pty {
  out = ''
  closed = false
  private dec = new TextDecoder('utf-8')
  binary = 0
  private constructor(public ws: WebSocket, public id: string) {
    ws.on('message', (d, isBinary) => {
      if (isBinary) this.binary++
      // output may arrive as binary frames that split UTF-8 sequences: decode as a stream
      const s = typeof d === 'string' ? d : this.dec.decode(d as Buffer, { stream: true })
      this.out += s
      // ConPTY and fish ask where the cursor is before they print; a real xterm answers this.
      if (s.includes('\x1b[6n')) this.send('\x1b[1;1R')
      // fish waits (up to 10 s) for the terminal's device attributes before its first prompt
      if (s.includes('\x1b[0c') || s.includes('\x1b[c')) this.send('\x1b[?62;22c')
    })
    ws.on('close', () => (this.closed = true))
  }

  static async open(id: string, project?: string, size: [number, number] = [100, 30], extra: Record<string, string> = {}) {
    const q = new URLSearchParams({ id, ...(project ? { project } : {}), ...extra })
    const ws = new WebSocket(`${wsBase()}/ws/pty?${q}`, wsOpts())
    await new Promise<void>((res, rej) => { ws.once('open', () => res()); ws.once('error', rej) })
    const p = new Pty(ws, id)
    ws.send(JSON.stringify({ r: size }))
    return p
  }

  send(i: string) { this.ws.send(JSON.stringify({ i })) }
  resize(cols: number, rows: number) { this.ws.send(JSON.stringify({ r: [cols, rows] })) }
  close() { this.ws.close() }

  async waitFor(re: RegExp | string, since = 0, ms = 15_000) {
    const end = Date.now() + ms
    while (Date.now() < end) {
      const s = this.out.slice(since)
      if (typeof re === 'string' ? s.includes(re) : new RegExp(re.source, re.flags.replace('g', '')).test(s)) return s
      if (this.closed) break
      await new Promise((r) => setTimeout(r, 50))
    }
    throw new Error(`pty ${this.id}: no ${re} in ${JSON.stringify(plain(this.out.slice(since)).slice(-400))}`)
  }

  /** Wait until the shell has printed nothing for `quiet` ms (e.g. PSReadLine redrawing after reattach/resize). */
  async settle(quiet = 500, ms = 8_000) {
    const end = Date.now() + ms
    let len = -1, since = Date.now()
    while (Date.now() < end) {
      if (this.out.length !== len) { len = this.out.length; since = Date.now() }
      else if (Date.now() - since >= quiet) return
      await new Promise((r) => setTimeout(r, 50))
    }
  }

  /** First prompt is up (133;B seen). */
  ready() { return this.waitFor(RE.B, 0, 20_000) }

  /** Type a command line + Enter, wait for its 133;D, return the raw output since the command and the exit code. */
  async run(cmd: string, ms = 15_000) {
    const mark = this.out.length
    this.send(cmd + '\r')
    const s = await this.waitFor(RE.D, mark, ms)
    const m = [...s.matchAll(RE.D)][0]
    // wait for the next prompt too, so the following run starts clean
    await this.waitFor(RE.B, mark + (m.index ?? 0), 5_000).catch(() => {})
    return { raw: s, text: plain(s), exit: m[1] === undefined ? null : Number(m[1]) }
  }
}

/** The command line a shell reported for the command in `raw`: pwsh's 633;E or fish's 133;C cmdline_url. */
export function cmdline(raw: string): string | null {
  const e = [...raw.matchAll(RE.E)][0]
  if (e) return e[1]
  const c = [...raw.matchAll(RE.CMDLINE)][0]
  return c ? decodeURIComponent(c[1]) : null
}
