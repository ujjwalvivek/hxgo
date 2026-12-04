<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { I, fileIcon } from '../lib/icons.js'
  const d = $derived(editor.view?.doc)
  const rel = $derived(d?.path ? d.path.split('/').slice(1).join('/') : d?.name || '[scratch]')
  const dir = $derived(rel.includes('/') ? rel.slice(0, rel.lastIndexOf('/') + 1) : '')
  const base = $derived(rel.slice(dir.length))
  const fi = $derived(fileIcon(base))
  const g = $derived(app.git[app.project])
  $effect(() => { if (app.project && !app.git[app.project]) app.loadGit(app.project) })
</script>

<div class="top">
  <button class="path ell" onclick={() => { app.tab = 'files'; app.open('files') }}>
    <span class="ic" style="color:{fi[1]}">{fi[0]}</span>
    {#if app.project}<span class="dim">{app.project}/</span>{/if}<span class="dim">{dir}</span><span class="b">{base}</span><span class="vh" data-testid="doc-name">{rel}</span>{#if d?.modified}<span class="mod" data-testid="doc-modified"> ●</span>{/if}
  </button>
  <button class="br" onclick={() => { app.tab = 'git'; app.open('files') }}>
    {#if g?.branch}<span class="ic acc">{I.branch}</span>{g.branch}{#if g.files?.length}<span class="n">±{g.files.length}</span>{/if}{#if g.ahead}<span class="dim"> ↑{g.ahead}</span>{/if}{#if g.behind}<span class="dim"> ↓{g.behind}</span>{/if}
    {:else}<span class="dim">hxgo</span>{/if}
  </button>
</div>

<style>
  .top { flex-shrink: 0; height: 26px; display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 0 0 0 4px;
    border-bottom: 1px solid var(--hx-border); background: linear-gradient(180deg, #321120, var(--hx-bg)); font-size: 12px; }
  .path { flex: 1; text-align: left; height: 26px; display: flex; align-items: center; }
  .path .ell, .path { min-width: 0; }
  .b { font-weight: 600; color: var(--hx-fg); }
  .mod { color: var(--hx-accent); }
  .br { height: 20px; margin-right: 3px; padding: 0 6px; white-space: nowrap; font-size: 11px; display: flex; align-items: center; gap: 2px;
    background: var(--hx-surface); border: 1px solid var(--hx-border); }
  .n { color: var(--hx-accent); margin-left: 4px; }
</style>
