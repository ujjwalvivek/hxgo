// HTTP helpers. Every /api and /agent call carries X-Hxgo so cross-site pages can't
// fire them without a (never granted) CORS preflight.
export const HDR = { 'X-Hxgo': '1' }

export async function api(path, body, method) {
  const opt = { method: method || (body === undefined ? 'GET' : 'POST'), headers: { ...HDR } }
  if (body !== undefined) { opt.headers['Content-Type'] = 'application/json'; opt.body = JSON.stringify(body) }
  const r = await fetch(path, opt)
  if ((r.headers.get('content-type') || '').includes('text/html')) throw new Error('hxgo answered with a web page instead of data: an old server is running, restart it with run.ps1')
  const t = await r.text()
  let j = null
  try { j = t ? JSON.parse(t) : null } catch { j = { text: t } }
  if (!r.ok) throw new Error((j && (j.error || j.message || j.text)) || `${r.status} ${r.statusText}`)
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
    const s = new WebSocket(wsUrl(url()))
    ws = s
    if (binary) s.binaryType = 'arraybuffer'
    onstate?.('connecting')
    s.onopen = () => { if (ws !== s) return; tries = 0; lastRx = Date.now(); onstate?.('open'); onopen?.() }
    s.onmessage = (e) => { if (ws !== s) return; lastRx = Date.now(); onmessage?.(e.data) }
    s.onclose = () => { if (ws !== s || dead) return; onstate?.('closed'); timer = setTimeout(connect, Math.min(5000, 250 * 2 ** tries++)) }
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
  return {
    send(d) { if (ws?.readyState === 1) { ws.send(typeof d === 'string' || d instanceof ArrayBuffer ? d : JSON.stringify(d)); return true } return false },
    get open() { return ws?.readyState === 1 },
    reconnect: connect,
    close() { dead = true; clearTimeout(timer); document.removeEventListener('visibilitychange', wake); try { ws?.close() } catch {} },
  }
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
