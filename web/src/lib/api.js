// HTTP helpers. Every /api and /agent call carries X-Hxgo so cross-site pages can't
// fire them without a (never granted) CORS preflight.
export const HDR = { 'X-Hxgo': '1' }

/** stable id for this browser: the server keys the editor session and the single-device lock on it */
export const clientId = localStorage.getItem('hx.client') || (() => { const id = crypto.randomUUID?.() || String(Math.random()).slice(2) + Date.now(); localStorage.setItem('hx.client', id); return id })()

/** One device at a time. The server answers a second device with {t:'busy'} + close 4409, and
 *  tells the old holder {t:'evicted'} + close 4410 when someone takes over. Sockets stop
 *  reconnecting while blocked; takeOver() reconnects them all with takeover set. */
export const gate = {
  state: 'ok', by: '', since: 0, takeover: false, socks: new Set(), listeners: new Set(),
  set(state, info = {}) {
    this.state = state; this.by = info.by || this.by; this.since = info.since || this.since
    if (state !== 'ok') for (const s of this.socks) s.suspend()   // the server leaves /ws/edit open on eviction: close it here
    for (const f of this.listeners) f()
  },
  takeOver() { this.takeover = true; this.set('ok'); for (const s of this.socks) s.reconnect() },
}
function gateFrame(d) {
  if (typeof d !== 'string' || !d.startsWith('{"t":"')) return false
  if (!d.startsWith('{"t":"busy"') && !d.startsWith('{"t":"evicted"')) return false
  try { const m = JSON.parse(d); gate.set(m.t, m); return true } catch { return false }
}

export async function api(path, body, method) {
  const opt = { method: method || (body === undefined ? 'GET' : 'POST'), headers: { ...HDR, 'X-Hxgo-Client': clientId } }
  if (gate.takeover) opt.headers['X-Hxgo-Takeover'] = '1'
  if (body !== undefined) { opt.headers['Content-Type'] = 'application/json'; opt.body = JSON.stringify(body) }
  const r = await fetch(path, opt)
  if ((r.headers.get('content-type') || '').includes('text/html')) throw new Error('hxgo answered with a web page instead of data: an old server is running, redeploy it')
  const t = await r.text()
  let j = null
  try { j = t ? JSON.parse(t) : null } catch { j = { text: t } }
  if (r.status === 409 && j?.code === 'busy') gate.set('busy', j)
  if (!r.ok) throw new Error((j && (j.error || j.message || j.text)) || `${r.status} ${r.statusText}`)
  return j
}
/** A file's bytes (images), with the same guard headers as api(). */
export async function apiBlob(path) {
  const r = await fetch(path, { headers: { ...HDR, 'X-Hxgo-Client': clientId } })
  if (!r.ok) { let m = `${r.status} ${r.statusText}`; try { const j = await r.json(); m = j.error || m } catch {} ; throw new Error(m) }
  return r.blob()
}
/** Send a file from the phone. `to` = a project folder (wire path); without it the file goes to the
 *  server's uploads folder for the agents, and the reply's `path` is its absolute path. */
export async function upload(file, to) {
  const q = new URLSearchParams({ name: file.name || 'image.png', ...(to ? { to } : {}) })
  const r = await fetch('/api/upload?' + q, { method: 'POST', headers: { ...HDR, 'X-Hxgo-Client': clientId, 'Content-Type': 'application/octet-stream' }, body: file })
  const j = await r.json().catch(() => ({}))
  if (!r.ok) throw new Error(j.error || `${r.status} ${r.statusText}`)
  return j
}
export const qs = (o) => new URLSearchParams(Object.entries(o).filter(([, v]) => v !== undefined && v !== null && v !== '')).toString()

export const wsUrl = (p) => `${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}${p}`

/** Reconnecting WebSocket. Reconnects with backoff, and right away when the page wakes
 *  (iOS kills sockets while the phone sleeps, often without a close event). */
export function rsock(path, { onopen, onmessage, onstate, binary } = {}) {
  let ws = null, dead = false, tries = 0, timer = null, lastRx = Date.now(), hiddenAt = 0
  const url = typeof path === 'function' ? path : () => path
  function connect() {
    clearTimeout(timer)
    if (dead) return
    try { ws?.close() } catch {}
    if (gate.state !== 'ok') return
    const u = url()
    const s = new WebSocket(wsUrl(u + (u.includes('?') ? '&' : '?') + 'client=' + encodeURIComponent(clientId) + (gate.takeover ? '&takeover=1' : '')))
    ws = s
    if (binary) s.binaryType = 'arraybuffer'
    onstate?.('connecting')
    s.onopen = () => { if (ws !== s) return; tries = 0; lastRx = Date.now(); onstate?.('open'); onopen?.(); setTimeout(() => (gate.takeover = false), 1500) }
    s.onmessage = (e) => { if (ws !== s) return; lastRx = Date.now(); if (gateFrame(e.data)) return; onmessage?.(e.data) }
    s.onclose = (e) => {
      if (ws !== s || dead) return
      onstate?.('closed')
      if (e.code === 4409) return gate.set('busy')
      if (e.code === 4410) return gate.set('evicted')
      timer = setTimeout(connect, Math.min(5000, 250 * 2 ** tries++))
    }
    s.onerror = () => {}
  }
  const wake = () => {
    if (document.visibilityState === 'hidden') { hiddenAt = Date.now(); return }
    // after a sleep, a socket that still says OPEN may be dead; start fresh
    if (!ws || ws.readyState > 1 || (hiddenAt && Date.now() - hiddenAt > 8000)) connect()
    hiddenAt = 0
  }
  document.addEventListener('visibilitychange', wake)
  addEventListener('online', connect)
  addEventListener('pageshow', (e) => e.persisted && connect())
  connect()
  const handle = {
    send(d) { if (ws?.readyState === 1) { ws.send(typeof d === 'string' || d instanceof ArrayBuffer ? d : JSON.stringify(d)); return true } return false },
    get open() { return ws?.readyState === 1 },
    reconnect: connect,
    suspend() { clearTimeout(timer); const w = ws; ws = null; try { w?.close() } catch {} },
    close() { dead = true; gate.socks.delete(handle); clearTimeout(timer); document.removeEventListener('visibilitychange', wake); try { ws?.close() } catch {} },
  }
  gate.socks.add(handle)
  return handle
}

/** Server-sent events over fetch (EventSource can't send headers). Calls onevent(obj) per data line. */
export function sse(url, onevent, onstate) {
  let ctl = null, dead = false, tries = 0
  async function run() {
    while (!dead) {
      ctl = new AbortController()
      try {
        const r = await fetch(url(), { headers: { ...HDR, Accept: 'text/event-stream' }, signal: ctl.signal })
        if (!r.ok || !r.body) throw new Error(r.status)
        onstate?.('open'); tries = 0
        const rd = r.body.pipeThrough(new TextDecoderStream()).getReader()
        let buf = ''
        for (;;) {
          const { value, done } = await rd.read()
          if (done) break
          buf += value
          let i
          while ((i = buf.indexOf('\n\n')) >= 0) {
            const chunk = buf.slice(0, i); buf = buf.slice(i + 2)
            const data = chunk.split('\n').filter((l) => l.startsWith('data:')).map((l) => l.slice(5).trimStart()).join('\n')
            if (data) { try { onevent(JSON.parse(data)) } catch {} }
          }
        }
      } catch {}
      if (dead) return
      onstate?.('closed')
      await new Promise((r) => setTimeout(r, Math.min(8000, 500 * 2 ** tries++)))
    }
  }
  run()
  const wake = () => document.visibilityState === 'visible' && ctl?.abort()
  document.addEventListener('visibilitychange', wake)
  return { close() { dead = true; ctl?.abort(); document.removeEventListener('visibilitychange', wake) }, restart() { ctl?.abort() } }
}
