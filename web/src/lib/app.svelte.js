// App-wide state: which sheet is open, projects, git status, live fs/git events.
import { api, qs, rsock, gate } from './api.js'
import { editor } from './editor.svelte.js'

export const IMAGE = /\.(png|jpe?g|gif|webp|avif|bmp|ico|svg)$/i

class App {
  sheet = $state(null)          // 'files' | 'term' | 'agent' | null
  tab = $state('files')         // files panel tab: 'files' | 'git'
  root = $state('')
  projects = $state.raw([])
  picked = $state('') // project chosen in Files when no doc is open
  git = $state({})              // project -> /api/git reply (or {error})
  toast = $state(null)
  issue = $state('')            // why the server can't be used, shown when offline
  fsTick = $state(0)            // bumps on fs_changed so trees refetch
  gitDiff = $state(null)        // {project, path} to show in Git tab
  repos = $state.raw(null)      // /api/repos reply: git repos under root
  gitRepo = $state('')          // repo picked in the Git tab ('' = current project)
  trees = $state({})            // project -> /api/tree reply, kept across panel opens
  image = $state(null)          // wire path of the image being viewed, or null
  upload = $state(null)         // the upload sheet: {kind:'agent'} or {kind:'folder', dir}
  preview = $state(false)       // markdown preview of the current buffer is open

  onRegain = []                 // reloads to run after taking hxgo back from another device

  project = $derived(editor.view?.doc?.project || this.picked || this.projects[0]?.name || '')

  async start() {
    this.loadProjects()
    // a load refused while another device held hxgo left projects empty: load again once we hold it
    let blocked = gate.state !== 'ok'
    gate.listeners.add(() => {
      if (gate.state !== 'ok') { blocked = true; return }
      if (!blocked) return
      blocked = false
      this.issue = ''
      this.loadProjects()
      for (const f of this.onRegain) f()
    })
    rsock('/ws/events', {
      onmessage: (d) => {
        let m; try { m = JSON.parse(d) } catch { return }
        if (m.t === 'fs_changed') { this.fsTick++; this.refreshGitSoon() }
        else if (m.t === 'git_changed') this.loadGit(m.project)
        else if (m.t === 'saved') this.refreshGitSoon()
      },
      onopen: () => { this.fsTick++; this.refreshGitSoon() },
    })
  }

  async loadProjects() {
    try { const r = await api('/api/projects'); this.root = r.root || ''; this.projects = r.projects || []; this.issue = ''; if (this.project) this.loadTree(this.project) }
    catch (e) {
      if (gate.state !== 'ok') return // the elsewhere wall explains it; reloaded on takeover
      this.issue = e.message === 'Failed to fetch' ? 'server not reachable' : e.message; this.say(this.issue, 'error')
    }
  }

  async loadTree(p) {
    try { this.trees[p] = await api('/api/tree?' + qs({ project: p })) } catch (e) { this.trees[p] = { error: e.message } }
  }

  async loadRepos() {
    try { const r = await api('/api/repos'); this.repos = r.repos || [] }
    catch { this.repos = this.projects.filter((p) => p.git).map((p) => ({ name: p.name, branch: null, changes: null })) }
  }

  pick(name) { this.picked = name }

  projectDir(name = this.project) {
    if (!this.root || !name) return ''
    const sep = this.root.includes('\\') ? '\\' : '/'
    return this.root.replace(/[\\/]+$/, '') + sep + name
  }

  async loadGit(project = this.project) {
    if (!project) return
    const p = this.projects.find((x) => x.name === project)
    if (p && p.git === false) { this.git = { ...this.git, [project]: { nogit: true } }; return }
    try { const r = await api('/api/git?' + qs({ project })); this.git = { ...this.git, [project]: r } }
    catch (e) { this.git = { ...this.git, [project]: { error: e.message } } }
  }
  #gitT = 0
  refreshGitSoon() { clearTimeout(this.#gitT); this.#gitT = setTimeout(() => this.loadGit(), 400) }

  open(sheet) { this.sheet = sheet; if (sheet === 'files' && this.tab === 'git') this.loadGit() }
  close() { this.sheet = null }

  say(text, level = 'info') { this.toast = { text, level, at: Date.now() } }

  /** Open a file in the editor and go back to it. path = "project/rel/path". */
  openFile(path, line, col) {
    // images open in the viewer, not as text
    if (IMAGE.test(path)) { this.image = path; this.sheet = null; return }
    editor.open(path, line)
    if (line != null && col > 0) editor.tap(line, col - 1) // 1-based column from a compiler message
    const p = path.split('/')[0]; if (p) this.pick(p); this.sheet = null }
}

export const app = new App()
