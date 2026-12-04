// Thin client for GET /ws/edit (PROTOCOL.md §1).
//
// Ordering trick: the server answers {"t":"buffers"} with a `buffers` message. Messages on one socket are
// handled in order, so once that reply arrives every frame/msg caused by earlier messages has arrived too.
// `sync()` uses this as a barrier, which lets tests assert on "the frame after X" without sleeping.
import WebSocket from 'ws'
import { wsBase, wsOpts } from './env'

export type Line = { n: number; text: string; hl: [number, number, string][]; diff: null | 'add' | 'mod' | 'del'; diag: string | null }
export type Frame = {
  t: 'frame'
  ack: number
  doc: { path: string | null; name: string; project: string | null; modified: boolean; lang: string | null; lines: number }
  mode: 'normal' | 'insert' | string
  top: number
  lines: Line[]
  sels: { l: number; from: number; to: number }[]
  cursors: { l: number; c: number; primary?: boolean }[]
  status: { pos: string; sel: string; sels: number; msg: string; diags: { e: number; w: number } }
  diags: unknown[]
}
export type Msg = { t: 'msg'; level: 'info' | 'warn' | 'error'; text: string }
export type Buffers = { t: 'buffers'; items: { path: string | null; name: string; modified: boolean; current: boolean }[] }
type Any = { t: string; [k: string]: any }

export class Edit {
  log: Any[] = []
  frame!: Frame
  seq = 0
  private waiters: (() => void)[] = []
  private constructor(public ws: WebSocket) {
    ws.on('message', (d) => {
      const m = JSON.parse(d.toString()) as Any
      this.log.push(m)
      if (m.t === 'frame') this.frame = m as Frame
      for (const w of this.waiters.splice(0)) w()
    })
    ws.on('close', () => { for (const w of this.waiters.splice(0)) w() })
  }

  /** Connect and say hello. Resolves with the first frame. */
  static async open(rows = 30, cols = 40): Promise<Edit> {
    const ws = new WebSocket(`${wsBase()}/ws/edit`, wsOpts())
    await new Promise<void>((res, rej) => { ws.once('open', () => res()); ws.once('error', rej) })
    const e = new Edit(ws)
    await e.sendUntil({ t: 'hello', rows, cols }, (m) => m.t === 'frame')
    return e
  }

  close() { this.ws.close() }

  /** Wait for a message at index >= since that matches. */
  waitFor<T extends Any = Any>(pred: (m: Any) => boolean, since = 0, ms = 5000): Promise<T> {
    return new Promise((res, rej) => {
      const end = Date.now() + ms
      const check = () => {
        for (let i = since; i < this.log.length; i++) if (pred(this.log[i])) return res(this.log[i] as T)
        if (this.ws.readyState > 1) return rej(new Error('socket closed'))
        if (Date.now() > end) return rej(new Error(`timed out waiting; last messages: ${JSON.stringify(this.log.slice(-3)).slice(0, 600)}`))
        this.waiters.push(check)
        setTimeout(check, Math.max(0, Math.min(250, end - Date.now())))
      }
      check()
    })
  }

  /** Send a message, then wait for a matching reply after it (default: the sync barrier). */
  async send(msg: object): Promise<Frame> {
    const mark = this.log.length
    this.ws.send(JSON.stringify(msg))
    await this.sync(mark)
    return this.frame
  }
  sendUntil<T extends Any = Any>(msg: object, until: (m: Any) => boolean): Promise<T> {
    const mark = this.log.length
    this.ws.send(JSON.stringify(msg))
    return this.waitFor<T>(until, mark)
  }

  /** Barrier: everything the server sent in response to earlier messages has arrived. */
  async sync(mark = this.log.length) {
    this.ws.send(JSON.stringify({ t: 'buffers' }))
    await this.waitFor((m) => m.t === 'buffers', mark)
  }

  /** Messages (`msg`) received since a mark. */
  msgsSince(mark: number) { return this.log.slice(mark).filter((m) => m.t === 'msg') as Msg[] }

  // ---- conveniences --------------------------------------------------------------------------
  async open(path: string, line?: number) {
    const f = await this.send(line === undefined ? { t: 'open', path } : { t: 'open', path, line })
    if (f.doc.path !== path) throw new Error(`open ${path}: frame shows ${f.doc.path}; msgs ${JSON.stringify(this.log.slice(-3))}`)
    return f
  }
  cmd(name: string, count = 1) { return this.send({ t: 'cmd', name, count }) }
  /** Run several commands in order and return the last frame. */
  async cmds(...names: string[]) { for (const n of names) await this.cmd(n); return this.frame }
  input(text: string) { return this.send({ t: 'input', seq: ++this.seq, text }) }
  key(key: string) { return this.send({ t: 'key', seq: ++this.seq, key }) }
  tap(line: number, col: number) { return this.send({ t: 'tap', line, col }) }
  scroll(top: number) { return this.send({ t: 'scroll', top }) }
  resize(rows: number, cols = 40) { return this.send({ t: 'resize', rows, cols }) }
  search(pattern: string, backwards = false) { return this.send({ t: 'search', pattern, backwards }) }
  command(line: string) { return this.send({ t: 'command', line }) }
  buffers() { return this.sendUntil<Buffers>({ t: 'buffers' }, (m) => m.t === 'buffers') }

  /** Command and collect the `msg`s it produced. */
  async commandMsgs(line: string) { const mark = this.log.length; await this.command(line); return this.msgsSince(mark) }
  async cmdMsgs(name: string) { const mark = this.log.length; await this.cmd(name); return this.msgsSince(mark) }

  // ---- frame readers -------------------------------------------------------------------------
  get primary() { const f = this.frame; return f.cursors.find((c) => c.primary) ?? f.cursors[0] }
  line(n: number) { return this.frame.lines.find((l) => l.n === n) }
  /** Visible text joined with \n (only meaningful for files that fit the viewport). */
  get text() { return this.frame.lines.map((l) => l.text).join('\n') }
  /** Selected text of the primary selection, rebuilt from `sels` (works for single-line selections). */
  selText(l = this.primary.l) {
    const line = this.line(l)!
    return this.frame.sels.filter((s) => s.l === l).map((s) => line.text.slice(s.from, s.to)).join('|')
  }
}
