// Terminal store: one xterm.js instance fed by /ws/pty, cut into command blocks with
// OSC 133 / 633 marks from the hxgo pwsh profile. xterm keeps the real screen state
// (cursor moves, colors, alt screen); the block view reads text back out of its buffer.
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { Unicode11Addon } from '@xterm/addon-unicode11'
import { api, rsock } from './api.js'
import { app } from './app.svelte.js'
import { ui } from './ui.svelte.js'
import { copyText, pasteText } from './clip.js'
import { TERM, current } from './theme.js'

const KEYS = { Backspace: '\x7f', Enter: '\r', Tab: '\t', Escape: '\x1b', Up: '\x1b[A', Down: '\x1b[B', Right: '\x1b[C', Left: '\x1b[D', Home: '\x1b[H', End: '\x1b[F', Delete: '\x1b[3~' }

/** Output lines kept per finished command block. */
const MAX_LINES = 3000

// VS Code 633;E escaping: \\ -> \, \xHH -> char
const unesc = (s) => s.replace(/\\(\\|x([0-9a-fA-F]{2}))/g, (_, a, h) => (h ? String.fromCharCode(parseInt(h, 16)) : '\\'))

class Term {
  shells = $state.raw([])
  id = $state('1')
  agentKind = $state('opencode')
  kind = 'pwsh'             // 'pwsh' (the shell: fish on Linux) | 'opencode' | 'claude' (the agent tab's TUI)
  fontSize = $state(11)
  blocks = $state.raw([])
  tick = $state(0)          // bumps after xterm parsed output (drives re-render)
  raw = $state(false)       // show the xterm screen instead of blocks
  alt = $state(false)       // program is on the alternate screen (vim, less, htop…)
  ctrl = $state(false)
  clip = $state('')         // text the program put on the clipboard (OSC 52), waiting for a tap to copy it
  clipAt = 0
  focusInput = null         // Agent: focuses its prompt field (set by the panel)
  conn = $state('closed')
  cwd = ''
  term = null; fit = null; sock = null; el = null
  pendingCmd = null
  started = false

  constructor({ kind = 'pwsh', id = null, fontSize = 11 } = {}) {
    this.kind = kind
    this.fontSize = fontSize
    this.id = id || '1'
  }

  sink = {
    text: (s) => {
      if (this.ctrl && s.length === 1) { this.ctrl = false; return this.send(String.fromCharCode(s.toUpperCase().charCodeAt(0) & 31)) }
      this.send(s)
    },
    key: (k) => { if (KEYS[k]) this.send(KEYS[k]) },
    ctrl: (ch) => this.send(String.fromCharCode(ch.toUpperCase().charCodeAt(0) & 31)),
  }

  send(d) { this.sock?.send({ i: d }) }
  /** Paste the phone's clipboard as a terminal paste (bracketed when the program asked for it). Call from a tap. */
  async pasteClipboard() {
    const t = await pasteText()
    if (t == null) return app.say('clipboard not readable', 'warn')
    if (t) this.term?.paste(t)
  }
  /** Copy what was selected: the program's own copy (OSC 52) if newer than `since`, else xterm's selection. Call from a tap. */
  copySelection(since = 0) {
    const text = this.clip && this.clipAt >= since ? this.clip : this.term?.getSelection() || ''
    if (!text) { app.say('nothing selected', 'warn'); return false }
    copyText(text).then((ok) => app.say(ok ? `copied ${text.length} chars` : 'copy failed', ok ? 'info' : 'error'))
    this.term?.clearSelection()
    return true
  }
  /** Agent: ask for a blank screen and a full repaint from the TUI (stale cells after scrolling). */
  redraw() { if (this.kind !== 'pwsh') this.sock?.send({ redraw: true }) }

  mount(el) {
    this.el = el
    if (!this.term) this.create()
    if (!this.term.element) this.term.open(el)
    const ta = this.term.textarea
    // xterm focuses its own textarea on every tap, which steals focus from ours and closes
    // the iOS keyboard a moment after it opened. Disabled, it can't take focus at all.
    if (ta) { ta.readOnly = true; ta.disabled = true; ta.tabIndex = -1; ta.setAttribute('inputmode', 'none'); ta.setAttribute('aria-hidden', 'true') }
    const ro = new ResizeObserver(() => this.refit())
    ro.observe(el)
    this.refit()
    // the cell width is measured when xterm opens; measured before the mono font loads,
    // the column count is off and the shell wraps at the wrong place
    document.fonts?.ready.then(() => { const o = this.term?.options; if (!o) return; const f = o.fontFamily; o.fontFamily = 'monospace'; o.fontFamily = f; this.refit() })
    return () => ro.disconnect()
  }

  create() {
    const t = new Terminal({ fontSize: this.fontSize, lineHeight: 1.15, fontFamily: "'hx mono', monospace", theme: TERM[current()], scrollback: 5000,
      allowProposedApi: true, cursorStyle: 'bar', cursorBlink: false, convertEol: false, drawBoldTextInBrightColors: false })
    const fit = new FitAddon()
    t.loadAddon(fit)
    // modern character widths (emoji, symbols), as ConPTY and TUIs count them; with xterm's
    // Unicode 6 table a wide glyph shifted the rest of its row and spilled onto the next one
    t.loadAddon(new Unicode11Addon())
    t.unicode.activeVersion = '11'
    this.term = t; this.fit = fit
    const p = t.parser
    const mark = (d) => { this.osc(d); return true }
    p.registerOscHandler(133, mark)
    p.registerOscHandler(633, (d) => {
      if (d.startsWith('E;')) { this.pendingCmd = unesc(d.slice(2).split(';')[0]); return true }
      if (/^[ABCD]/.test(d)) return mark(d)
      return true
    })
    p.registerOscHandler(7, (d) => { this.cwd = d; return true })
    // OSC 52: a program copied text (opencode copies a mouse selection this way). iOS only lets a
    // tap write the clipboard, so keep it for the copy key.
    p.registerOscHandler(52, (d) => {
      const b64 = d.slice(d.indexOf(';') + 1)
      if (!b64 || b64 === '?') return true
      try { this.clip = new TextDecoder().decode(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))); this.clipAt = performance.now() } catch {}
      return true
    })
    let raf = 0
    t.onWriteParsed(() => {
      if (raf) return
      raf = requestAnimationFrame(() => { raf = 0; this.alt = t.buffer.active.type === 'alternate'; this.tick++ })
    })
    t.onResize(({ cols, rows }) => this.sock?.send({ r: [cols, rows] }))
    // xterm answers terminal queries (cursor position etc.) through onData; forward them
    t.onData((d) => this.send(d))
    t.onBinary((d) => this.send(d))
  }

  osc(d) {
    const t = this.term, now = performance.now()
    const kind = d[0]
    const last = this.blocks.at(-1)
    if (kind === 'A') { if (last && last.exit == null && last.start) this.finish(last, null) }
    else if (kind === 'C') {
      // pwsh sends the command line as 633;E before C; fish 4 puts it in C itself (cmdline_url=)
      const url = /;cmdline_url=([^;]*)/.exec(d)
      let cmd = this.pendingCmd ?? ''
      if (!cmd && url) try { cmd = decodeURIComponent(url[1]) } catch { cmd = url[1] }
      this.pendingCmd = null
      // clear / cls wipe the screen and its scrollback: start the block list over too
      if (/^\s*(clear|cls|clear-host)\s*$/i.test(cmd)) { this.blocks = []; this.remember(cmd.trim()); return }
      const b = { id: Math.random(), cmd, cwd: this.cwd, start: t.registerMarker(0), end: null, exit: null, t0: now, t1: 0, open: false }
      this.blocks = [...this.blocks.slice(-199), b]
      if (cmd) this.remember(cmd)
    } else if (kind === 'D') {
      if (last && last.exit == null) { const code = d.split(';')[1]; this.finish(last, code === undefined || code === '' ? 0 : Number(code)) }
    }
  }
  finish(b, code) {
    // Keep the output as text now. Read back from the screen later, a block went wrong as soon as
    // the screen changed under it: clear wiped it ("scrolled out of history") and line markers
    // shifted onto a later command's output.
    b.out = this.lines(b).slice(-MAX_LINES)
    b.exit = code ?? 0; b.end = this.term.registerMarker(0); b.t1 = performance.now(); this.blocks = [...this.blocks]
  }

  /** Text lines of a block's output, wrapped lines joined back together. */
  lines(b) {
    if (b.out) return b.out
    const buf = this.term?.buffer.normal
    if (!buf || !b.start || b.start.isDisposed || b.start.line < 0) return ['(scrolled out of history)']
    let from = b.start.line
    const to = b.end && !b.end.isDisposed ? b.end.line : buf.baseY + buf.cursorY + 1
    const out = []
    for (let i = from; i < to; i++) {
      const l = buf.getLine(i)
      if (!l) continue
      const s = l.translateToString(true)
      if (l.isWrapped && out.length) out[out.length - 1] += s; else out.push(s)
    }
    // first line is usually the prompt line the command was typed on
    if (out.length && (out[0].includes(b.cmd) || /^PS .*>/.test(out[0]))) out.shift()
    while (out.length && !out.at(-1).trim()) out.pop()
    return out
  }

  /** The line the cursor is on, split at the cursor (what the prompt box shows). */
  cursorLine() {
    const t = this.term
    if (!t) return ['', '']
    const b = t.buffer.active
    const l = b.getLine(b.baseY + b.cursorY)
    const s = l ? l.translateToString(false) : ''
    return [s.slice(0, b.cursorX), s.slice(b.cursorX).replace(/\s+$/, '')]
  }

  zoom(d) { this.setFont(this.fontSize + d) }
  setFont(n) {
    this.fontSize = Math.max(8, Math.min(14, Number(n) || this.fontSize))
    if (this.term && this.term.options.fontSize !== this.fontSize) { this.term.options.fontSize = this.fontSize; this.refit() }
  }

  refit() {
    if (!this.fit || !this.el || !this.el.clientWidth || !this.term) return
    let d
    try { d = this.fit.proposeDimensions() } catch { return }
    if (!d || !(d.cols > 0) || !(d.rows > 0)) return
    // While the iOS keyboard is up the rows stay as they were: the screen is anchored to the bottom
    // (the prompt stays in view) and its top is hidden behind the header. Shrinking the pty made the
    // program re-lay itself out twice per keyboard open/close, and the screen jumped.
    const rows = screen.kb && this.term.rows > d.rows ? this.term.rows : d.rows
    if (d.cols !== this.term.cols || rows !== this.term.rows) this.term.resize(d.cols, rows)
  }

  start(project) {
    if (this.started) return
    this.started = true
    if (this.kind === 'pwsh') this.loadShells()
    this.connect(project)
  }
  restart() { this.kill() }
  connect(project = app.project) {
    this.sock?.close()
    const id = this.id
    const kind = this.kind === 'pwsh' ? '' : `&kind=${this.kind}`
    this.sock = rsock(() => `/ws/pty?id=${encodeURIComponent(id)}${kind}${project && this.kind === 'pwsh' ? `&project=${encodeURIComponent(project)}` : ''}`, {
      binary: true,
      onstate: (s) => (this.conn = s),
      onopen: () => {
        // the server replays recent output on attach: start from a clean screen
        this.term.reset(); this.blocks = []; this.pendingCmd = null
        this.sock.send({ r: [this.term.cols, this.term.rows] })
        if (this.kind === 'pwsh') this.loadShells()
      },
      onmessage: (d) => this.term.write(typeof d === 'string' ? d : new Uint8Array(d)),
    })
  }
  async loadShells() { try { const r = await api('/api/shells'); this.shells = (Array.isArray(r) ? r : r.shells || []).filter((s) => (s.kind || 'pwsh') === 'pwsh' && s.id !== 'agent') } catch {} }
  switchTo(id) { this.id = String(id); this.connect() }
  /** Agent tab: the sessions it can show (opencode and claude TUIs, each its own pty on the server). */
  agents = $state.raw([])
  async loadAgents() { try { const r = await api('/api/shells'); this.agents = (Array.isArray(r) ? r : r.shells || []).filter((s) => s.kind === 'opencode' || s.kind === 'claude') } catch {} }
  /** Show one agent session: `id` on the server, running `kind`. The first of each kind keeps the old
   *  ids (agent = opencode, claude), so sessions from before carry on. */
  useSession(id, kind) {
    kind = kind === 'claude' ? 'claude' : 'opencode'
    id = id || agentBase(kind)
    if (id === this.id && kind === this.kind) return
    this.kind = kind; this.id = id; this.agentKind = kind
    if (this.started) this.connect()
  }
  /** A new session of `kind` beside the running ones: claude-2, opencode-3… */
  newAgentId(kind) {
    const taken = new Set(this.agents.map((a) => a.id).concat(this.id))
    if (!taken.has(agentBase(kind))) return agentBase(kind)
    let n = 2
    while (taken.has(`${kind}-${n}`)) n++
    return `${kind}-${n}`
  }
  /** the shell's name from its title ("fish · notes-cli"), for labels */
  shellName() { return (this.shells.find((s) => s.title)?.title || 'shell').split(' · ')[0] }
  newShell() {
    const n = Math.max(0, ...this.shells.map((s) => Number(s.id) || 0), Number(this.id) || 0) + 1
    this.switchTo(n)
  }
  async kill() {
    try { await api('/api/shells/kill', { id: this.id }) } catch (e) { app.say(e.message, 'error') }
    if (this.kind !== 'pwsh') return this.connect()
    await this.loadShells()
    const other = this.shells.find((s) => s.id !== this.id && s.alive !== false)
    this.switchTo(other ? other.id : '1')
  }

  history() { return ui.hist[app.project || '_'] || [] }
  remember(cmd) { const k = app.project || '_'; const h = this.history().filter((c) => c !== cmd); h.unshift(cmd); ui.hist = { ...ui.hist, [k]: h.slice(0, 12) } }
  run(cmd) { this.send(cmd + '\r') }

  /** cwd from OSC 7 ("file://host/C:/x/y") -> "C:\x\y" */
  cwdPath(cwd) {
    if (!cwd) return ''
    let p = cwd.replace(/^file:\/\/[^/]*/, '')
    try { p = decodeURIComponent(p) } catch {}
    if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1)
    return p
  }
  /** "src/main.rs" said by a command run in cwd -> "project/src/main.rs" on the wire, or null */
  wirePath(ref, cwd) {
    const root = (app.root || '').replace(/\\/g, '/').replace(/\/+$/, '')
    let p = ref.replace(/\\/g, '/')
    const base = this.cwdPath(cwd).replace(/\\/g, '/') || (root && app.project ? `${root}/${app.project}` : '')
    if (!/^[A-Za-z]:\//.test(p) && !p.startsWith('/')) p = `${base}/${p}`
    const parts = []
    for (const s of p.split('/')) { if (s === '..') parts.pop(); else if (s && s !== '.') parts.push(s) }
    p = parts.join('/')
    if (!root) return null
    const r = root.replace(/^\//, '')
    if (p.toLowerCase().startsWith(r.toLowerCase() + '/')) return p.slice(r.length + 1)
    return null
  }
}

/** Set by the app: the iOS keyboard is up. */
export const screen = { kb: false }

// path:line(:col) as printed by rustc, tsc, node, python tracebacks, eslint…
export const REF = /(?:^|[\s("'`])((?:[A-Za-z]:)?[\w.\-\\/@]*[\w\-]\.[A-Za-z0-9]{1,8})(?::|", line |\()(\d+)(?:[:,](\d+))?/g
export function refs(line) {
  const out = []
  for (const m of line.matchAll(REF)) out.push({ file: m[1], line: Number(m[2]), col: m[3] ? Number(m[3]) : null, text: m[0].trim() })
  return out
}

const agentBase = (kind) => (kind === 'claude' ? 'claude' : 'agent')
/** "claude", "claude 2", "opencode" for a session id */
export const agentLabel = (id, kind) => { const m = /-(\d+)$/.exec(id || ''); return m ? `${kind} ${m[1]}` : kind }

export const term = new Term()
// the Agent tab: the real opencode TUI in its own persistent pty, started in the projects root
export const agentTerm = new Term({ kind: 'opencode', id: 'agent', fontSize: 10 })
