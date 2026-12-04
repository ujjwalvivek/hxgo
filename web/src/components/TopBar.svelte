<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  const d = $derived(editor.view?.doc)
  const rel = $derived(d?.path ? d.path.split('/').slice(1).join('/') : d?.name || '[scratch]')
  const g = $derived(app.git[app.project])
  $effect(() => { if (app.project && !app.git[app.project]) app.loadGit(app.project) })
</script>

<div class="top">
  <button class="path ell" onclick={() => { app.tab = 'files'; app.open('files') }}>
    {#if app.project}<span class="dim">{app.project} › </span>{/if}<span class="acc b" data-testid="doc-name">{rel}</span>{#if d?.modified}<span class="mod" data-testid="doc-modified"> ●</span>{/if}
  </button>
  <button class="br" onclick={() => { app.tab = 'git'; app.open('files') }}>
    {#if g?.branch}<span class="dim">{'\ue0a0'} {g.branch}</span>{#if g.files?.length}<span class="acc"> ±{g.files.length}</span>{/if}{#if g.ahead}<span class="dim"> ↑{g.ahead}</span>{/if}{:else}<span class="dim">hxgo</span>{/if}
  </button>
</div>

<style>
  .top { flex-shrink: 0; height: 28px; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 0 0 0 10px; border-bottom: 1px solid var(--hx-border); background: var(--hx-bg); font-size: 12px; }
  .path { flex: 1; text-align: left; height: 28px; }
  .b { font-weight: 600; } .mod { color: var(--hx-accent); }
  .br { height: 28px; padding: 0 10px; white-space: nowrap; font-size: 11px; }
</style>
