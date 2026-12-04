<script>
  import { api, qs } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'
  import { editor } from '../lib/editor.svelte.js'
  import { I, fileIcon } from '../lib/icons.js'

  let q = $state('')
  let found = $state.raw([])
  const trees = $derived(app.trees)
  let open = $state(new Set(JSON.parse(localStorage.getItem('hx.open') || '[]')))
  let creating = $state(null)     // dir path where a new file is being named, or '#project'
  let newName = $state('')
  const cur = $derived(editor.view?.doc?.path)

  // expand the current project the first time
  $effect(() => { const p = app.project; if (p && !open.has(p) && !localStorage.getItem('hx.open')) toggle(p) })
  // refetch expanded projects on fs events
  $effect(() => { app.fsTick; for (const p of app.projects) if (open.has(p.name)) loadTree(p.name) })

  const loadTree = (p) => app.loadTree(p)
  function toggle(path) {
    const s = new Set(open)
    s.has(path) ? s.delete(path) : s.add(path)
    open = s
    localStorage.setItem('hx.open', JSON.stringify([...s]))
    if (!path.includes('/')) { app.pick(path); if (!trees[path]) loadTree(path) }
  }

  // fuzzy find, debounced
  let t = 0
  $effect(() => {
    const s = q.trim()
    clearTimeout(t)
    if (!s) { found = []; return }
    t = setTimeout(async () => {
      try { const r = await api('/api/find?' + qs({ q: s, limit: 50 })); if (q.trim() === s) found = r.items || [] } catch (e) { found = [] }
    }, 90)
  })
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
  async function newProject() {
    const name = newName.trim()
    creating = null; newName = ''
    if (!name) return
    try { await api('/api/projects', { name, git: true }); await app.loadProjects(); app.pick(name); if (!open.has(name)) toggle(name); app.say(`created ${name}`) }
    catch (e) { app.say(e.message, 'error') }
  }
  const pad = (d) => `padding-left:${4 + d * 12}px;background-image:${guides(d)}`
  // faint indent guides, one per level
  const guides = (d) => d < 1 ? 'none' : Array.from({ length: d }, (_, i) => `linear-gradient(90deg, transparent ${9 + i * 12}px, rgba(190,114,140,.18) ${9 + i * 12}px, rgba(190,114,140,.18) ${10 + i * 12}px, transparent ${10 + i * 12}px)`).join(',')
</script>

<label class="find"><span class="vh">Find file or project</span>
  <span class="sic">{I.search}</span><input data-testid="file-search" class="inp s" bind:value={q} placeholder="find file or project" autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint="go"
    onkeydown={(e) => { if (e.key === 'Enter' && found[0]) found[0].path.includes('/') ? app.openFile(found[0].path) : (q = '', toggle(found[0].path)) }}>
  {#if q}<button class="clr" onclick={() => (q = '')} aria-label="Clear">✕</button>{/if}
</label>

<div class="list">
  {#if q.trim()}
    {#each found as f}
      <button data-testid="find-result" data-path={f.path} class="r" onclick={() => (f.path.includes('/') ? app.openFile(f.path) : ((q = ''), app.pick(f.path), !open.has(f.path) && toggle(f.path)))}>
        <span class="ic" style="color:{fileIcon(f.path.split('/').pop())[1]}">{f.path.includes('/') ? fileIcon(f.path.split('/').pop())[0] : I.folder}</span><span class="ell">{#each hlParts(f.path, f.indices) as p}<span class:m={p.m}>{p.s}</span>{/each}</span>
      </button>
    {:else}<div class="note">no match</div>{/each}
  {:else}
    <div class="cap sec">projects</div>
    {#each list as r}
      {#if r.project}
        <div data-testid="tree-item" data-path={r.project.name} data-dir="true" class="r proj" class:on={r.project.name === app.project}>
          <button class="lbl ell" onclick={() => toggle(r.project.name)}><span class="chev" class:o={open.has(r.project.name)}>{I.chev}</span><span class="ic acc">{r.project.git ? I.git : I.folder}</span>{r.project.name}</button>
          {#if open.has(r.project.name)}<button class="add" onclick={() => { creating = r.project.name; newName = '' }} aria-label="New file">+</button>{/if}
        </div>
      {:else if r.create}
        <form class="r" style={pad(r.depth)} onsubmit={(e) => { e.preventDefault(); create(r.create) }}>
          <!-- svelte-ignore a11y_autofocus -->
          <input class="inp sm" bind:value={newName} placeholder="name.ext or folder/" autofocus autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" onblur={() => setTimeout(() => (creating = null), 150)}>
        </form>
      {:else if r.note}
        <div class="note" style={pad(r.depth)}>{r.note}</div>
      {:else if r.n.dir}
        <div data-testid="tree-item" data-path={r.n.path} data-dir="true" data-git={r.n.git || ''} class="r" style={pad(r.depth)}>
          <button class="lbl ell" onclick={() => toggle(r.n.path)}><span class="chev" class:o={open.has(r.n.path)}>{I.chev}</span><span class="ic fo">{open.has(r.n.path) ? I.folderOpen : I.folder}</span>{r.n.name}</button>
          {#if r.n.git}<span class="g g-{r.n.git}">{r.n.git}</span>{/if}
          {#if open.has(r.n.path)}<button class="add" onclick={() => { creating = r.n.path; newName = '' }} aria-label="New file here">+</button>{/if}
        </div>
      {:else}
        <button data-testid="tree-item" data-path={r.n.path} data-git={r.n.git || ''} class="r file" class:on={r.n.path === cur} style={pad(r.depth)} onclick={() => app.openFile(r.n.path)}>
          <span class="chev"></span><span class="ic" style="color:{fileIcon(r.n.name)[1]}">{fileIcon(r.n.name)[0]}</span><span class="ell">{r.n.name}</span>{#if r.n.git}<span class="g g-{r.n.git}">{r.n.git}</span>{/if}
        </button>
      {/if}
    {/each}
  {/if}
</div>

{#if creating === '#project'}
  <form class="newp" onsubmit={(e) => { e.preventDefault(); newProject() }}>
    <!-- svelte-ignore a11y_autofocus -->
    <input data-testid="new-project-name" class="inp" bind:value={newName} placeholder="project-name" autofocus autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false">
    <button class="btn pri" data-testid="new-project-create">Create</button><button type="button" class="btn" onclick={() => (creating = null)}>✕</button>
  </form>
{:else}
  <button data-testid="new-project" class="btn out np" onclick={() => { creating = '#project'; newName = '' }}>+ New project</button>
{/if}

<style>
  .find { position: relative; display: block; flex-shrink: 0; }
  .sic { position: absolute; left: 8px; top: 8px; color: var(--hx-muted); pointer-events: none; }
  .inp.s { padding-left: 26px; }
  .chev { display: inline-block; width: 12px; font-size: 8px; color: var(--hx-dim); transition: transform .12s; } .chev.o { transform: rotate(90deg); }
  .fo { color: var(--hx-muted); }
  .lbl { display: flex; align-items: center; }
  .clr { position: absolute; right: 0; top: 0; width: 32px; height: 32px; color: var(--hx-muted); }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; }
  .sec { padding: 3px 0 1px; }
  .r { display: flex; align-items: center; gap: 4px; min-height: var(--row-h); width: 100%; text-align: left; flex-shrink: 0; padding-right: 4px; }
  .lbl { flex: 1; text-align: left; height: var(--row-h); }
  .proj { padding-left: 0; font-weight: 600; } .proj.on .lbl { color: var(--hx-accent); }
  .file.on { background-color: var(--hx-panel); color: var(--hx-fg); font-weight: 600; box-shadow: inset 2px 0 0 var(--hx-accent); }
  .file:active, .lbl:active { background-color: var(--hx-plum); }
  .file .ell { flex: 1; }
  .g { width: 16px; height: 16px; line-height: 16px; text-align: center; flex-shrink: 0; background: rgba(29,9,18,.5); }
  .add { width: 28px; height: 22px; flex-shrink: 0; border: 1px solid var(--hx-border); color: var(--hx-accent); }
  .m { color: var(--hx-accent); font-weight: 600; }
  .note { color: var(--hx-muted); font-size: 11px; padding: 6px 8px; }
  .inp.sm { height: 26px; }
  .np { flex-shrink: 0; border-style: dashed; }
  .newp { display: flex; gap: var(--gap); flex-shrink: 0; }
</style>
