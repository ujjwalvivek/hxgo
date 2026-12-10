<script>
  import { api, qs, upload } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'
  import { editor } from '../lib/editor.svelte.js'
  import { fileIcon } from '../lib/icons.js'
  import Icon from './Icon.svelte'
  import CodeStats from './CodeStats.svelte'
  import { ui } from '../lib/ui.svelte.js'

  let q = $state(ui.query)
  $effect(() => { ui.query = q })
  let found = $state.raw([])
  const trees = $derived(app.trees)
  const open = $derived(new Set(ui.expanded || []))
  let creating = $state(null)     // dir path where a new file is being named, or '#project'
  let newName = $state('')
  const cur = $derived(editor.view?.doc?.path)

  // expand the current project the first time
  $effect(() => { const p = app.project; if (p && ui.loaded && ui.expanded === null) toggle(p) })
  // refetch expanded projects on fs events
  $effect(() => { app.fsTick; for (const p of app.projects) if (open.has(p.name)) loadTree(p.name) })

  const loadTree = (p) => app.loadTree(p)
  // the folder the code stats are about: the last one opened, else the open file's, else the project
  let statsPick = $state('')
  const statsDir = $derived(statsPick && statsPick.split('/')[0] === app.project ? statsPick : cur ? cur.slice(0, cur.lastIndexOf('/')) || app.project : app.project)
  function toggle(path) {
    if (!open.has(path)) statsPick = path
    const s = new Set(open)
    s.has(path) ? s.delete(path) : s.add(path)
    ui.expanded = [...s]
    if (!path.includes('/')) { app.pick(path); if (!trees[path]) loadTree(path) }
  }

  // what the search box looks for: file names (fuzzy) or text inside files (ripgrep, like helide's
  // space /), in the current repo or in all of them
  let mode = $state('names')
  let scope = $state('repo')
  let hits = $state.raw([])     // text mode: [{path, items:[{line, col, text, ranges}]}]
  let hitNote = $state('')
  const scopeName = $derived(scope === 'repo' ? app.project : '')

  // fuzzy find, debounced
  let t = 0
  $effect(() => {
    const s = q.trim()
    clearTimeout(t)
    if (mode !== 'names') return
    if (!s) { found = []; return }
    t = setTimeout(async () => {
      try { const r = await api('/api/find?' + qs({ q: s, limit: 50 })); if (q.trim() === s) found = r.items || [] } catch (e) { found = [] }
    }, 90)
  })
  // text search, debounced a little longer (it reads files)
  let tg = 0
  $effect(() => {
    const s = q.trim(), project = scopeName
    clearTimeout(tg)
    if (mode !== 'text') return
    if (s.length < 2) { hits = []; hitNote = s ? 'type two or more characters' : ''; return }
    hitNote = 'searching…'
    tg = setTimeout(async () => {
      try {
        const r = await api('/api/grep?' + qs({ q: s, project, limit: 300 }))
        if (q.trim() !== s || scopeName !== project) return
        const by = new Map()
        for (const it of r.items || []) { if (!by.has(it.path)) by.set(it.path, []); by.get(it.path).push(it) }
        hits = [...by].map(([path, items]) => ({ path, items }))
        const n = (r.items || []).length
        hitNote = n ? `${n}${r.truncated ? '+' : ''} lines in ${by.size} files${r.literal ? ' · as plain text' : ''}` : 'no match'
      } catch (e) { hits = []; hitNote = e.message }
    }, 250)
  })
  /** text with the match ranges marked (UTF-16 columns, as JS strings index) */
  function mark(text, ranges) {
    const out = []; let at = 0
    for (const [a, b] of ranges || []) { if (a > at) out.push({ s: text.slice(at, a), m: false }); out.push({ s: text.slice(a, b), m: true }); at = b }
    if (at < text.length) out.push({ s: text.slice(at), m: false })
    return out
  }
  function hlParts(path, idx) {
    const set = new Set(idx || [])
    const out = []
    for (let i = 0; i < path.length; i++) {
      const m = set.has(i)
      if (out.length && out.at(-1).m === m) out.at(-1).s += path[i]; else out.push({ s: path[i], m })
    }
    return out
  }

  function rows() {
    const out = []
    const walk = (n, depth) => {
      for (const c of n.children || []) {
        out.push({ n: c, depth })
        if (c.dir && open.has(c.path)) walk(c, depth + 1)
        if (creating === c.path) out.push({ create: c.path, depth: depth + 1 })
      }
    }
    for (const p of app.projects) {
      out.push({ project: p, depth: 0 })
      if (open.has(p.name)) {
        const tr = trees[p.name]
        if (!tr) out.push({ note: 'loading…', depth: 1 })
        else if (tr.error) out.push({ note: tr.error, depth: 1 })
        else { if (creating === p.name) out.push({ create: p.name, depth: 1 }); walk(tr, 1) }
      }
    }
    return out
  }
  const list = $derived(rows())

  async function create(dir) {
    const name = newName.trim()
    creating = null; newName = ''
    if (!name) return
    const path = `${dir}/${name}`.replace(/\/+/g, '/')
    try {
      if (name.endsWith('/')) { await api('/api/mkdir', { path: path.replace(/\/$/, '') }); loadTree(dir.split('/')[0]) }
      else { await api('/api/file', { path }); app.openFile(path) }
    } catch (e) { app.say(e.message, 'error') }
  }
  // files from the phone into a folder (photos, a downloaded file); names are never overwritten
  async function uploadTo(dir, input) {
    const files = [...input.files]; input.value = ''
    for (const f of files) {
      try { const r = await upload(f, dir); app.say(`uploaded ${r.wire}`) } catch (e) { app.say(`upload: ${e.message}`, 'error') }
    }
    loadTree(dir.split('/')[0])
  }
  async function newProject() {
    const name = newName.trim()
    creating = null; newName = ''
    if (!name) return
    try { await api('/api/projects', { name, git: true }); await app.loadProjects(); app.pick(name); if (!open.has(name)) toggle(name); app.say(`created ${name}`) }
    catch (e) { app.say(e.message, 'error') }
  }
  const pad = (d) => `padding-left:${4 + d * 12}px`
</script>

<label class="find"><span class="vh">Find file or project</span>
  <Icon n="search" class="sic" /><input data-testid="file-search" class="inp s" bind:value={q} placeholder={mode === 'text' ? `search text in ${scopeName || 'all repos'}` : 'find file or project'} autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint={mode === 'text' ? 'search' : 'go'}
    onkeydown={(e) => { if (e.key !== 'Enter') return; if (mode === 'text') { const h = hits[0]?.items[0]; if (h) app.openFile(h.path, h.line, h.col + 1); return } if (found[0]) found[0].path.includes('/') ? app.openFile(found[0].path) : (q = '', toggle(found[0].path)) }}>
  {#if q}<button class="clr" onclick={() => (q = '')} aria-label="Clear"><Icon n="times" /></button>{/if}
</label>

<div class="modes">
  <button data-testid="find-names" class:on={mode === 'names'} onclick={() => (mode = 'names')}>names</button>
  <button data-testid="find-text" class:on={mode === 'text'} onclick={() => (mode = 'text')}>text</button>
  {#if mode === 'text'}
    <span class="sp2"></span>
    <button data-testid="find-scope" class="scope ell" onclick={() => (scope = scope === 'repo' ? 'all' : 'repo')}>{scope === 'repo' ? app.project || 'this repo' : 'all repos'} <span class="dim">⇄</span></button>
  {/if}
</div>

<div class="list">
  {#if mode === 'text' && q.trim()}
    {#if hitNote}<div class="note" data-testid="grep-note">{hitNote}</div>{/if}
    {#each hits as h}
      <div class="gf"><Icon n={fileIcon(h.path.split('/').pop())[0]} style="color:{fileIcon(h.path.split('/').pop())[1]}" /><span class="ell">{h.path}</span></div>
      {#each h.items as it}
        <button data-testid="grep-hit" data-path={h.path} data-line={it.line + 1} class="gh" onclick={() => app.openFile(h.path, it.line, it.col + 1)}>
          <span class="ln">{it.line + 1}</span><span class="gt">{#each mark(it.text.trimStart(), (it.ranges || []).map(([a, b]) => [a - (it.text.length - it.text.trimStart().length), b - (it.text.length - it.text.trimStart().length)])) as p}<span class:m={p.m}>{p.s}</span>{/each}</span>
        </button>
      {/each}
    {/each}
  {:else if q.trim()}
    {#each found as f}
      <button data-testid="find-result" data-path={f.path} class="r" onclick={() => (f.path.includes('/') ? app.openFile(f.path) : ((q = ''), app.pick(f.path), !open.has(f.path) && toggle(f.path)))}>
        <Icon n={f.path.includes('/') ? fileIcon(f.path.split('/').pop())[0] : 'repo'} style="color:{f.path.includes('/') ? fileIcon(f.path.split('/').pop())[1] : 'var(--hx-accent)'}" /><span class="ell">{#each hlParts(f.path, f.indices) as p}<span class:m={p.m}>{p.s}</span>{/each}</span>
      </button>
    {:else}<div class="note">no match</div>{/each}
  {:else}
    <div class="rule sec">projects <b>{app.projects?.length || ''}</b></div>
    {#each list as r}
      {#if r.project}
        <div data-testid="tree-item" data-path={r.project.name} data-dir="true" class="r proj" class:on={r.project.name === app.project}>
          <button class="lbl ell" onclick={() => toggle(r.project.name)}><Icon n={open.has(r.project.name) ? 'chevDown' : 'chev'} class="chev" /><Icon n={r.project.git ? 'repo' : 'folder'} class="acc" />{r.project.name}</button>
          {#if open.has(r.project.name)}<label class="add up" aria-label="Upload files here"><Icon n="upload" /><input type="file" multiple hidden data-testid="upload-input" onchange={(e) => uploadTo(r.project.name, e.currentTarget)}></label><button class="add" onclick={() => { creating = r.project.name; newName = '' }} aria-label="New file">+</button>{/if}
        </div>
      {:else if r.create}
        <form class="r" style={pad(r.depth)} onsubmit={(e) => { e.preventDefault(); create(r.create) }}>
          <!-- svelte-ignore a11y_autofocus -->
          <input class="inp sm" bind:value={newName} placeholder="name.ext or folder/" autofocus autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" onblur={() => setTimeout(() => (creating = null), 150)}>
        </form>
      {:else if r.note}
        <div class="note" style={pad(r.depth)}>{r.note}</div>
      {:else if r.n.dir}
        <div data-testid="tree-item" data-path={r.n.path} data-dir="true" data-git={r.n.git || ''} class="r">
          {#each { length: r.depth } as _}<span class="gd"></span>{/each}<button class="lbl ell" onclick={() => toggle(r.n.path)}><Icon n={open.has(r.n.path) ? 'chevDown' : 'chev'} class="chev" /><Icon n={open.has(r.n.path) ? 'folderOpen' : 'folder'} class="fo" />{r.n.name}</button>
          {#if r.n.git}<span class="g g-{r.n.git}">{r.n.git}</span>{/if}
          {#if open.has(r.n.path)}<label class="add up" aria-label="Upload files here"><Icon n="upload" /><input type="file" multiple hidden data-testid="upload-input" onchange={(e) => uploadTo(r.n.path, e.currentTarget)}></label><button class="add" onclick={() => { creating = r.n.path; newName = '' }} aria-label="New file here">+</button>{/if}
        </div>
      {:else}
        <button data-testid="tree-item" data-path={r.n.path} data-git={r.n.git || ''} class="r file" class:on={r.n.path === cur} onclick={() => app.openFile(r.n.path)}>
          {#each { length: r.depth } as _}<span class="gd"></span>{/each}<span class="chev sp"></span><Icon n={fileIcon(r.n.name)[0]} style="color:{fileIcon(r.n.name)[1]}" /><span class="ell">{r.n.name}</span>{#if r.n.git}<span class="g g-{r.n.git}">{r.n.git}</span>{/if}
        </button>
      {/if}
    {/each}
  {/if}
</div>

<CodeStats dir={statsDir} />

{#if creating === '#project'}
  <form class="newp" onsubmit={(e) => { e.preventDefault(); newProject() }}>
    <!-- svelte-ignore a11y_autofocus -->
    <input data-testid="new-project-name" class="inp" bind:value={newName} placeholder="project-name" autofocus autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false">
    <button class="btn pri" data-testid="new-project-create">Create</button><button type="button" class="btn" onclick={() => (creating = null)}><Icon n="times" /></button>
  </form>
{:else}
  <button data-testid="new-project" class="btn out np" onclick={() => { creating = '#project'; newName = '' }}><Icon n="plus" />new project</button>
{/if}

<style>
  .find { position: relative; display: block; flex-shrink: 0; margin-top: 2px; }
  .modes { display: flex; gap: var(--gap); flex-shrink: 0; margin-top: var(--gap); }
  .modes button { height: 24px; padding: 0 10px; border: 1px solid var(--hx-border); color: var(--hx-muted); font-size: 11px; }
  .modes button.on { border-color: var(--hx-accent); color: var(--hx-accent); font-weight: 600; }
  .modes .sp2 { flex: 1; }
  .modes .scope { max-width: 55%; color: var(--hx-fg); }
  .gf { display: flex; align-items: center; gap: 6px; padding: 6px 2px 2px; font-weight: 600; flex-shrink: 0; min-width: 0; }
  .gh { display: flex; gap: 6px; width: 100%; text-align: left; padding: 3px 2px 3px 6px; flex-shrink: 0; align-items: baseline; }
  .gh:active { background-color: var(--hx-plum); }
  .gh .ln { color: var(--hx-dim); font-size: 10px; min-width: 3ch; text-align: right; flex-shrink: 0; }
  .gh .gt { white-space: pre-wrap; word-break: break-all; min-width: 0; color: var(--hx-out); }
  .find :global(.sic) { position: absolute; left: 8px; top: 9px; color: var(--hx-muted); pointer-events: none; }
  .inp.s { padding-left: 28px; }
  .clr { position: absolute; right: 0; top: 0; width: 32px; height: 32px; color: var(--hx-muted); display: grid; place-items: center; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; }
  .sec { padding: 6px 2px 3px; }
  .r { display: flex; align-items: stretch; gap: 0; min-height: var(--row-h); width: 100%; text-align: left; flex-shrink: 0; padding-right: 4px; }
  .r > :global(.ico) { align-self: center; margin-right: 6px; }
  .r .ell { align-self: center; }
  /* indent guides: one hairline per level, drawn by real elements */
  .gd { flex: 0 0 8px; border-right: 1px solid var(--hx-border); margin-right: 4px; }
  .gd:first-child { margin-left: 0; }
  .r :global(.chev) { width: 12px; height: 12px; margin: 0 2px 0 1px; color: var(--hx-dim); align-self: center; }
  .sp { display: inline-block; width: 15px; flex-shrink: 0; }
  .r :global(.fo) { color: var(--hx-muted); margin-right: 6px; }
  .r :global(.acc) { color: var(--hx-accent); margin-right: 6px; }
  .lbl { flex: 1; display: flex; align-items: center; text-align: left; min-height: var(--row-h); }
  .proj { font-weight: 600; } .proj.on .lbl { color: var(--hx-accent); }
  /* the selected-file marker is drawn over the row edge, so file and folder rows share one indent */
  .file { position: relative; }
  .file.on { background-color: var(--hx-panel); color: var(--hx-fg); font-weight: 600; }
  .file.on::before { content: ''; position: absolute; left: 0; top: 0; bottom: 0; width: 2px; background: var(--hx-accent); }
  .file:active, .lbl:active { background-color: var(--hx-plum); }
  .file .ell { flex: 1; }
  .g { width: 16px; text-align: center; flex-shrink: 0; align-self: center; font-size: 10px; }
  .add { width: 26px; height: 20px; align-self: center; flex-shrink: 0; border: 1px solid var(--hx-border); color: var(--hx-accent); }
  .m { color: var(--hx-accent); font-weight: 600; text-decoration: underline; text-underline-offset: 2px; }
  .note { color: var(--hx-muted); font-size: 11px; padding: 6px 8px; }
  .inp.sm { height: 26px; }
  .add.up { display: grid; place-items: center; margin-right: var(--gap); }
  .np { flex-shrink: 0; justify-content: flex-start; border-color: var(--hx-border); color: var(--hx-muted); font-weight: 400; }
  .newp { display: flex; gap: var(--gap); flex-shrink: 0; }
</style>
