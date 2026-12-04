// Thin opencode client over the /agent proxy (opencode's v1 HTTP API + /event SSE).
import { api, qs, sse } from './api.js'
import { app } from './app.svelte.js'

class Agent {
  sessions = $state.raw([])
  sid = $state('')
  msgs = $state.raw([])        // [{info, parts}]
  status = $state('idle')      // idle | busy | retry
  perms = $state.raw([])       // pending permission requests
  providers = $state.raw([])
  model = $state(JSON.parse(localStorage.getItem('hx.model') || 'null')) // {providerID, modelID} or null = server default
  defaults = $state({})
  error = $state('')
  dir = ''
  stream = null

  q(extra = {}) { return '?' + qs({ directory: this.dir, ...extra }) }

  async start() {
    const dir = app.projectDir()
    if (!dir) { this.error = 'open a project first'; return }
    if (dir === this.dir && this.stream) return this.reload()
    this.dir = dir; this.error = ''; this.sid = ''; this.msgs = []; this.perms = []
    this.stream?.close()
    this.stream = sse(() => '/agent/event' + this.q(), (e) => this.onEvent(e), (s) => s === 'open' && this.reload())
    try {
      const p = await api('/agent/config/providers' + this.q())
      this.providers = p.providers || []; this.defaults = p.default || {}
    } catch {}
    await this.loadSessions()
    const saved = localStorage.getItem('hx.sid.' + dir)
    const s = this.sessions.find((x) => x.id === saved) || this.sessions[0]
    if (s) this.select(s.id)
  }

  async loadSessions() {
    try {
      const all = await api('/agent/session' + this.q())
      const norm = (p) => (p || '').replace(/\\/g, '/').replace(/\/$/, '').toLowerCase()
      this.sessions = (all || []).filter((s) => !s.parentID && (!s.directory || norm(s.directory) === norm(this.dir))).sort((a, b) => b.time.updated - a.time.updated)
    } catch (e) { this.error = e.message }
  }
  async select(id) { this.sid = id; localStorage.setItem('hx.sid.' + this.dir, id); this.msgs = []; this.perms = []; await this.reload() }
  async reload() {
    if (!this.sid) return
    try { this.msgs = await api(`/agent/session/${this.sid}/message` + this.q()) || [] } catch (e) { this.error = e.message }
    try { const st = await api('/agent/session/status' + this.q()); const s = st?.[this.sid]; this.status = s?.type || 'idle' } catch {}
  }
  async newSession() {
    try { const s = await api('/agent/session' + this.q(), {}); await this.loadSessions(); await this.select(s.id) } catch (e) { this.error = e.message }
  }
  async send(text) {
    if (!text.trim()) return
    if (!this.sid) await this.newSession()
    if (!this.sid) return
    const body = { parts: [{ type: 'text', text }] }
    if (this.model) body.model = this.model
    // show it right away; the server's message.updated replaces it
    const tmp = { info: { id: 'tmp' + Date.now(), role: 'user', time: { created: Date.now() } }, parts: [{ id: 'tmp', type: 'text', text }] }
    this.msgs = [...this.msgs, tmp]
    this.status = 'busy'
    try { await api(`/agent/session/${this.sid}/prompt_async` + this.q(), body) } catch (e) { this.error = e.message; this.status = 'idle' }
  }
  async abort() { try { await api(`/agent/session/${this.sid}/abort` + this.q(), {}) } catch (e) { this.error = e.message } }
  async reply(perm, response) {
    this.perms = this.perms.filter((p) => p.id !== perm.id)
    try { await api(`/agent/session/${perm.sessionID}/permissions/${perm.id}` + this.q(), { response }) } catch (e) { this.error = e.message }
  }
  setModel(m) { this.model = m; localStorage.setItem('hx.model', JSON.stringify(m)) }

  onEvent(e) {
    const p = e.properties || {}
    switch (e.type) {
      case 'message.updated': {
        const info = p.info
        if (info.sessionID !== this.sid) return
        const i = this.msgs.findIndex((m) => m.info.id === info.id)
        let msgs = this.msgs
        if (info.role === 'user') msgs = msgs.filter((m) => !String(m.info.id).startsWith('tmp'))
        if (i >= 0) msgs = msgs.map((m) => (m.info.id === info.id ? { ...m, info } : m))
        else msgs = [...msgs, { info, parts: [] }]
        this.msgs = msgs
        break
      }
      case 'message.part.updated': {
        const part = p.part
        if (part.sessionID !== this.sid) return
        let found = false
        const msgs = this.msgs.map((m) => {
          if (m.info.id !== part.messageID) return m
          found = true
          const j = m.parts.findIndex((x) => x.id === part.id)
          const parts = j >= 0 ? m.parts.map((x) => (x.id === part.id ? part : x)) : [...m.parts, part]
          return { ...m, parts }
        })
        this.msgs = found ? msgs : [...msgs, { info: { id: part.messageID, role: 'assistant', sessionID: this.sid, time: { created: Date.now() } }, parts: [part] }]
        break
      }
      case 'message.part.removed':
        if (p.sessionID !== this.sid) return
        this.msgs = this.msgs.map((m) => (m.info.id === p.messageID ? { ...m, parts: m.parts.filter((x) => x.id !== p.partID) } : m))
        break
      case 'session.status': if (p.sessionID === this.sid) this.status = p.status?.type || 'idle'; break
      case 'session.idle': if (p.sessionID === this.sid) this.status = 'idle'; break
      case 'session.error': if (!p.sessionID || p.sessionID === this.sid) { this.error = p.error?.data?.message || p.error?.name || 'agent error'; this.status = 'idle' } break
      case 'permission.updated': if (p.sessionID === this.sid) this.perms = [...this.perms.filter((x) => x.id !== p.id), p]; break
      case 'permission.replied': this.perms = this.perms.filter((x) => x.id !== p.permissionID); break
      case 'session.updated': case 'session.created': this.loadSessions(); break
      case 'file.edited': app.refreshGitSoon(); break
    }
  }
}

export const agent = new Agent()
