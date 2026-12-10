// /ws/edit client. The server owns the editor; we draw its frames. Typing is echoed
// locally right away (single cursor, insert mode) and replayed on top of every frame
// until the server acks it. Unacked input survives sleeps, reconnects and reloads.
import { copyText, pasteText } from './clip.js'
import { rsock, clientId, gate, api } from './api.js'

const LS = localStorage

function loadQueue() { try { return JSON.parse(LS.getItem('hx.queue') || '[]') } catch { return [] } }

class Editor {
  view = $state.raw(null)       // what we draw: last frame + local echo
  conn = $state('connecting')
  msg = $state(null)            // {level,text,at}
  buffers = $state.raw(null)    // reply to {t:'buffers'}
  completion = $state.raw(null) // {l, from, to, items} while the popup is up (insert mode)
  hover = $state(null)          // markdown from the language server, until dismissed
  preview = $state.raw(null)   // last 'preview' reply: {id, rev, path, html}
  #ct = 0
  base = null                   // last frame from the server
  queue = loadQueue()           // unacked [{seq, m}]
  pending = $state(this.queue.length)  // unacked count, for the status bar
  pendingAt = $state(0)         // when the oldest unacked edit was sent
  seq = Number(LS.getItem('hx.seq') || 0)
  lastAck = Number(LS.getItem('hx.ack') || 0)
  size = { rows: 30, cols: 40 }
  sock = null

  start() {
    if (this.sock) return
    this.sock = rsock('/ws/edit', {
      onstate: (s) => (this.conn = s),
      onopen: () => {
        this.sock.send({ t: 'hello', rows: this.size.rows, cols: this.size.cols, client: clientId, takeover: gate.takeover || undefined, last_seq: this.lastAck })
        for (const q of this.queue) this.sock.send(q.m)
      },
      onmessage: (d) => { let m; try { m = JSON.parse(d) } catch { return } this.onMessage(m) },
    })
  }

  onMessage(m) {
    if (m.t === 'frame') return this.onFrame(m)
    if (m.t === 'msg') { this.msg = { level: m.level || 'info', text: m.text, at: Date.now() }; return }
    if (m.t === 'buffers') { this.buffers = m.items || []; return }
    if (m.t === 'completion') { this.completion = this.view?.mode === 'insert' && m.items?.length ? m : null; return }
    if (m.t === 'hover') { this.hover = m.text || null; return }
    if (m.t === 'preview') { this.preview = m; return }
    if (m.t === 'register') { const w = this.#regWait.shift(); w?.(m.text ?? ''); return }
  }

  onFrame(f) {
    const b = this.base
    if (b && f.doc && b.doc && f.doc.id != null && f.doc.id === b.doc.id && f.doc.rev != null && b.doc.rev != null
      && f.doc.rev < b.doc.rev && !(f.ack > (b.ack ?? 0))) return // stale
    if (typeof f.ack === 'number') {
      if (f.ack > this.lastAck) { this.lastAck = f.ack; LS.setItem('hx.ack', f.ack) }
      if (this.queue.length) { this.queue = this.queue.filter((q) => q.seq > f.ack); this.saveQueue() }
    }
    this.base = f
    if (f.mode !== 'insert' && this.completion) this.completion = null
    this.view = this.replay(f)
  }

  saveQueue() {
    LS.setItem('hx.queue', JSON.stringify(this.queue.slice(-500)))
    this.pending = this.queue.length
    this.pendingAt = this.queue[0]?.at || Date.now()
  }

  replay(f) {
    if (!this.queue.length) return f
    let v = f
    for (const q of this.queue) v = echo(v, q.m)
    return v
  }

  push(m) {
    m.seq = ++this.seq
    LS.setItem('hx.seq', this.seq)
    this.queue.push({ seq: m.seq, m, at: Date.now() })
    this.saveQueue()
    this.view = echo(this.view, m)
    this.sock?.send(m)
  }

  // --- API used by the UI
  input(text) {
    if (!text) return
    this.push({ t: 'input', text })
    // completion follows typing: word chars and member access ask again, anything else closes it
    if (/[\w.:]$/.test(text)) this.askCompletion(); else this.completion = null
  }
  key(key) {
    this.push({ t: 'key', key })
    if (key === 'Backspace' && this.completion) this.askCompletion(); else this.completion = null
  }
  askCompletion() { clearTimeout(this.#ct); this.#ct = setTimeout(() => this.view?.mode === 'insert' && this.sock?.send({ t: 'complete' }), 120) }
  acceptCompletion(index) { this.completion = null; clearTimeout(this.#ct); this.push({ t: 'complete_accept', index }) }
  cmd(name, count = 1) { this.send({ t: 'cmd', name, count }) }
  #regWait = []
  /** y: yank, and put the yanked text on the phone's clipboard too (call from the tap). */
  yank() {
    this.cmd('yank')
    const text = new Promise((res) => { this.#regWait.push(res); setTimeout(() => res(''), 4000) })
    this.send({ t: 'register' })
    copyText(text)
  }
  /** Paste the phone's clipboard after the selection (call from the tap). */
  async pasteClipboard(before = false) {
    const text = await pasteText()
    if (text == null) { this.msg = { level: 'warn', text: 'clipboard not readable', at: Date.now() }; return }
    if (!text) { this.msg = { level: 'info', text: 'clipboard is empty', at: Date.now() }; return }
    if (this.view?.mode === 'insert') return this.input(text)
    this.send({ t: 'set_register', text })
    this.cmd(before ? 'paste_before' : 'paste_after')
  }
  open(path, line) { this.send(line == null ? { t: 'open', path } : { t: 'open', path, line }) }
  tap(line, col) { this.send({ t: 'tap', line, col }) }
  scroll(top) { this.send({ t: 'scroll', top: Math.max(0, top) }) }
  search(pattern, backwards = false) { this.send({ t: 'search', pattern, backwards }) }
  replace(pattern, w, all) { this.push({ t: 'replace', pattern, with: w, all: !!all }) }
  command(line) { this.send({ t: 'command', line }) }
  /** swipe: next (+1) or previous (-1) open buffer, wrapping */
  async cycleBuffer(dir) {
    let items = []
    try { const r = await api('/api/buffers'); items = Array.isArray(r) ? r : r?.items || [] } catch {}
    if (items.length < 2) { this.msg = { level: 'info', text: items.length ? 'only one buffer open' : 'no buffers', at: Date.now() }; return }
    const path = this.view?.doc?.path
    let i = items.findIndex((b) => b.current); if (i < 0) i = items.findIndex((b) => b.path === path)
    const n = (Math.max(0, i) + dir + items.length) % items.length, b = items[n]
    if (b.id != null) this.send({ t: 'switch', id: b.id }); else this.open(b.path)
    this.msg = { level: 'info', text: `buffer ${n + 1}/${items.length} · ${b.name || (b.path || '').split('/').pop()}`, at: Date.now() }
  }
  listBuffers() { this.buffers = null; this.send({ t: 'buffers' }) }
  send(m) { if (!this.sock?.send(m)) this.msg = { level: 'warn', text: 'offline, reconnecting', at: Date.now() } }
  resize(rows, cols) {
    if (rows === this.size.rows && cols === this.size.cols) return
    this.size = { rows, cols }
    this.sock?.send({ t: 'resize', rows, cols })
  }
}

// ---- local echo: apply an input/key op to a frame (single cursor, insert mode only)
function echo(f, m) {
  if (!f || f.mode !== 'insert' || !f.cursors || f.cursors.length !== 1) return f
  const cur = f.cursors[0]
  const li = f.lines.findIndex((l) => l.n === cur.l)
  if (li < 0) return f
  const lines = f.lines.slice()
  const line = { ...lines[li] }
  const t = line.text
  let c = Math.min(cur.c, t.length), L = cur.l
  const shift = (hl, at, d) => (hl || []).map(([a, b, k]) => [a >= at ? a + d : a, b > at || (b === at && d > 0 && a < at) ? b + d : b, k]).filter(([a, b]) => b > a)
  if (m.t === 'input') {
    const s = m.text
    if (s.includes('\n')) return f
    line.text = t.slice(0, c) + s + t.slice(c); line.hl = shift(line.hl, c, s.length); c += s.length
    lines[li] = line
  } else if (m.key === 'Backspace') {
    if (c > 0) {
      const w = c >= 2 && /[\uDC00-\uDFFF]/.test(t[c - 1]) ? 2 : 1
      line.text = t.slice(0, c - w) + t.slice(c); line.hl = shift(line.hl, c, -w).map(([a, b, k]) => [Math.max(a, 0), b, k]); c -= w
      lines[li] = line
    } else if (li > 0 && lines[li - 1].n === L - 1) {
      const prev = { ...lines[li - 1] }
      c = prev.text.length; prev.text += t; prev.hl = (prev.hl || []).concat((line.hl || []).map(([a, b, k]) => [a + c, b + c, k]))
      lines[li - 1] = prev; lines.splice(li, 1)
      for (let i = li; i < lines.length; i++) lines[i] = { ...lines[i], n: lines[i].n - 1 }
      L -= 1
    } else return f
  } else if (m.key === 'Delete') {
    if (c >= t.length) return f
    line.text = t.slice(0, c) + t.slice(c + 1); line.hl = shift(line.hl, c + 1, -1); lines[li] = line
  } else if (m.key === 'Enter') {
    const ind = (t.match(/^[ \t]*/) || [''])[0].slice(0, c)
    const head = { ...line, text: t.slice(0, c), hl: (line.hl || []).filter(([a]) => a < c).map(([a, b, k]) => [a, Math.min(b, c), k]), diag: line.diag }
    const tail = { n: L + 1, text: ind + t.slice(c), hl: (line.hl || []).filter(([, b]) => b > c).map(([a, b, k]) => [Math.max(a, c) - c + ind.length, b - c + ind.length, k]), diff: 'add', diag: null }
    lines.splice(li, 1, head, tail)
    for (let i = li + 2; i < lines.length; i++) lines[i] = { ...lines[i], n: lines[i].n + 1 }
    L += 1; c = ind.length
  } else if (m.key === 'Left') { if (c === 0) return f; c -= 1 }
  else if (m.key === 'Right') { if (c >= t.length) return f; c += 1 }
  else return f
  return { ...f, lines, sels: [], cursors: [{ ...cur, l: L, c }], doc: f.doc && { ...f.doc, modified: true }, status: f.status && { ...f.status, pos: `${L + 1}:${c + 1}` } }
}

export const editor = new Editor()
