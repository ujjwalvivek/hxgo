<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { fileIcon } from '../lib/icons.js'
  import Icon from './Icon.svelte'
  const d = $derived(editor.view?.doc)
  const rel = $derived(d?.path ? d.path.split('/').slice(1).join('/') : d?.name || '[scratch]')
  const dir = $derived(rel.includes('/') ? rel.slice(0, rel.lastIndexOf('/') + 1) : '')
  const base = $derived(rel.slice(dir.length))
  const fi = $derived(fileIcon(base))
  const g = $derived(app.git[app.project])
  const md = $derived(d?.lang === 'markdown')
  $effect(() => { if (app.project && !app.git[app.project]) app.loadGit(app.project) })
</script>

<div class="top">
  <button class="path ell" onclick={() => { app.tab = 'files'; app.open('files') }}>
    <Icon n={fi[0]} style="color:{fi[1]}" />
    <span class="ell">{#if app.project}<span class="p">{app.project}</span><span class="sep">/</span>{/if}<span class="p">{dir}</span><span class="b">{base}</span></span><span class="vh" data-testid="doc-name">{rel}</span>{#if d?.modified}<span class="mod" data-testid="doc-modified">[+]</span>{/if}
  </button>
  {#if md}<button class="pv" data-testid="preview-open" onclick={() => (app.preview = true)} aria-label="Markdown preview"><Icon n="doc" />preview</button>{/if}
  <button class="br" onclick={() => { app.tab = 'git'; app.open('files') }}>
    {#if g?.branch}<Icon n="branch" /><span>{g.branch}</span>{#if g.files?.length}<span class="c">+{g.files.length}</span>{/if}{#if g.ahead}<span class="ab"><Icon n="ahead" size="10px" />{g.ahead}</span>{/if}{#if g.behind}<span class="ab"><Icon n="behind" size="10px" />{g.behind}</span>{/if}
    {:else}<span class="p">hxgo</span>{/if}
  </button>
</div>

<style>
  /* a mode-coloured edge on the left, the path in two weights, the branch as plain text on the right */
  .top { flex-shrink: 0; height: 24px; display: flex; align-items: center; gap: 6px; border-left: 3px solid var(--hx-accent); border-bottom: 1px solid var(--hx-border); background: var(--hx-bg); font-size: 12px; }
  .path { flex: 1; min-width: 0; height: 24px; display: flex; align-items: center; gap: 5px; padding-left: 5px; text-align: left; }
  .p { color: var(--hx-muted); } .sep { color: var(--hx-dim); }
  .b { font-weight: 600; color: var(--hx-fg); }
  .mod { color: var(--hx-accent); font-weight: 600; margin-left: 4px; flex-shrink: 0; }
  .pv { height: 24px; display: flex; align-items: center; gap: 4px; padding: 0 8px; font-size: 11px; color: var(--hx-accent); border-left: 1px solid var(--hx-border); white-space: nowrap; }
  .br { height: 24px; display: flex; align-items: center; gap: 4px; padding: 0 6px; white-space: nowrap; font-size: 11px; color: var(--hx-fg); border-left: 1px solid var(--hx-border); }
  .br :global(.ico) { color: var(--hx-accent); }
  .c { color: var(--hx-warn); } .ab { display: inline-flex; align-items: center; color: var(--hx-muted); }
  .ab :global(.ico) { color: var(--hx-muted); }
</style>
