// UI state that survives refreshes, reopens and other devices: kept on the PC in
// /api/state (services), with localStorage only as a cache so the first paint is right.
// The editor itself (buffers, cursor, mode) is restored by the engine on hello.
import { api } from './api.js'
import { app } from './app.svelte.js'
import { term, agentTerm } from './term.svelte.js'
import { valid } from './theme.js'

const CACHE = 'hx.ui'

class UI {
  expanded = $state.raw(null)   // folders open in Files (null = never touched: auto-expand the project)
  query = $state('')            // Files search text
  commitMsg = $state('')
  started = $state(false)       // a session exists: skip the start screen
  hist = $state.raw({})         // terminal history per project
  haptics = $state(true)        // tick on key taps
  theme = $state('paper')       // paper | rose
  agent = $state('opencode')    // the agent tab: opencode | claude
  agentId = $state('')          // its session id on the server ('' = the first of that kind)
  agentLast = $state.raw({})    // kind -> the session last shown, for the claude/opencode switch
  loaded = $state(false)
  #t = 0

  snapshot() {
    return {
      sheet: app.sheet, tab: app.tab, gitRepo: app.gitRepo, picked: app.picked,
      haptics: this.haptics, theme: this.theme, agent: this.agent, agentId: this.agentId, agentLast: this.agentLast, expanded: this.expanded, query: this.query, commitMsg: this.commitMsg, started: this.started, hist: this.hist,
      shell: term.id, termFont: term.fontSize, termRaw: term.raw, agentFont: agentTerm.fontSize,
    }
  }

  apply(s) {
    if (!s || typeof s !== 'object') return
    if ('sheet' in s) app.sheet = s.sheet || null
    if (s.tab) app.tab = s.tab
    if ('gitRepo' in s) app.gitRepo = s.gitRepo || ''
    if (s.picked) app.picked = s.picked
    if ('expanded' in s) this.expanded = Array.isArray(s.expanded) ? s.expanded : null
    if (typeof s.query === 'string') this.query = s.query
    if (typeof s.commitMsg === 'string') this.commitMsg = s.commitMsg
    if (s.started) this.started = true
    if ('haptics' in s) this.haptics = s.haptics !== false
    if (s.theme) this.theme = valid(s.theme)
    if (s.agent) this.agent = s.agent === 'claude' ? 'claude' : 'opencode'
    if (typeof s.agentId === 'string') this.agentId = s.agentId
    if (s.agentLast && typeof s.agentLast === 'object') this.agentLast = s.agentLast
    if (s.hist && typeof s.hist === 'object') this.hist = s.hist
    if (s.shell && !term.started) term.id = String(s.shell)
    if (s.termFont) term.setFont(s.termFont)
    if ('termRaw' in s) term.raw = !!s.termRaw
    if (s.agentFont) agentTerm.setFont(s.agentFont)
  }

  /** paint from the local cache before anything renders */
  boot() { try { this.apply(JSON.parse(localStorage.getItem(CACHE) || '{}')) } catch {} }

  async start() {
    try { this.apply(await api('/api/state')) } catch {}
    this.loaded = true
    // refused while another device held hxgo: read the PC's state again after taking over
    app.onRegain.push(async () => { try { this.apply(await api('/api/state')) } catch {} })
    $effect.root(() => {
      $effect(() => {
        const s = this.snapshot()
        const j = JSON.stringify(s)
        localStorage.setItem(CACHE, j)
        clearTimeout(this.#t)
        this.#t = setTimeout(() => api('/api/state', s, 'PATCH').catch(() => {}), 300)
      })
    })
  }
}

export const ui = new UI()
