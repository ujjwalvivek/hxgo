<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { fileIcon } from '../lib/icons.js'
  import Icon from './Icon.svelte'
  import { api } from '../lib/api.js'
  const d = $derived(editor.view?.doc)
  const rel = $derived(d?.path ? d.path.split('/').slice(1).join('/') : d?.name || '[scratch]')
  const dir = $derived(rel.includes('/') ? rel.slice(0, rel.lastIndexOf('/') + 1) : '')
  const base = $derived(rel.slice(dir.length))
  const fi = $derived(fileIcon(base))
  const g = $derived(app.git[app.project])
  const md = $derived(d?.lang === 'markdown')

  // open files, like the terminal's shells and the agent's sessions: tap the name for the list,
  // switch with a tap, close with ✕ (two taps when it has unsaved changes)
  let open = $state(false), bufs = $state.raw([]), armed = $state(null)
  async function load() { try { const r = await api('/api/buffers'); bufs = Array.isArray(r) ? r : r.items || [] } catch { bufs = [] } }
  function toggle() { open = !open; armed = null; if (open) load() }
  function go(b) { open = false; if (b.id != null && !b.current) editor.send({ t: 'switch', id: b.id }) }
  async function close(b) {
    if (b.modified && armed !== b.id) { armed = b.id; return }
    armed = null
    const back = bufs.find((x) => x.current && x.id !== b.id)?.id
    editor.send({ t: 'switch', id: b.id })
    editor.command(b.modified ? 'q!' : 'q')
    if (back != null) editor.send({ t: 'switch', id: back })
    setTimeout(load, 150)
  }
  $effect(() => { if (app.project && !app.git[app.project]) app.loadGit(app.project) })
</script>

<div class="top">
  <button class="path ell" data-testid="buffers-open" onclick={toggle}>
    <Icon n={fi[0]} style="color:{fi[1]}" />
    <span class="ell">{#if app.project}<span class="p">{app.project}</span><span class="sep">/</span>{/if}<span class="p">{dir}</span><span class="b">{base}</span></span><span class="vh" data-testid="doc-name">{rel}</span>{#if d?.modified}<span class="mod" data-testid="doc-modified">[+]</span>{/if}<Icon n={open ? 'chevDown' : 'chev'} class="chev" />
  </button>
  {#if md}<button class="pv" data-testid="preview-open" onclick={() => (app.preview = true)} aria-label="Markdown preview"><Icon n="doc" />preview</button>{/if}
  <button class="br" onclick={() => { app.tab = 'git'; app.open('files') }}>
    {#if g?.branch}<Icon n="branch" /><span>{g.branch}</span>{#if g.files?.length}<span class="c">+{g.files.length}</span>{/if}{#if g.ahead}<span class="ab"><Icon n="ahead" size="10px" />{g.ahead}</span>{/if}{#if g.behind}<span class="ab"><Icon n="behind" size="10px" />{g.behind}</span>{/if}
    {:else}<span class="p">hxgo</span>{/if}
  </button>
</div>
{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => (open = false)}></div>
  <div class="bufs" data-testid="buffers">
    {#each bufs as b}
      <div class="bf" class:on={b.current} data-testid="buffer" data-path={b.path || ''}>
        <button class="nm ell" onclick={() => go(b)}><span class="ell">{b.path ? b.path : b.name}</span>{#if b.modified}<span class="mod">[+]</span>{/if}</button>
        <button class="x" class:warn={armed === b.id} data-testid="buffer-close" onclick={() => close(b)} aria-label="Close">{armed === b.id ? 'discard?' : '✕'}</button>
      </div>
    {:else}<div class="dim note">no files open</div>{/each}
    <button class="browse" data-testid="buffers-browse" onclick={() => { open = false; app.tab = 'files'; app.open('files') }}><Icon n="folder" />browse files</button>
  </div>
{/if}

<style>
  /* a mode-coloured edge on the left, the path in two weights, the branch as plain text on the right */
  .top { flex-shrink: 0; height: 24px; display: flex; align-items: center; gap: 6px; border-left: 3px solid var(--hx-accent); border-bottom: 1px solid var(--hx-border); background: var(--hx-bg); font-size: 12px; }
  .path { flex: 1; min-width: 0; height: 24px; display: flex; align-items: center; gap: 5px; padding-left: 5px; text-align: left; }
  .p { color: var(--hx-muted); } .sep { color: var(--hx-dim); }
  .b { font-weight: 600; color: var(--hx-fg); }
  .path :global(.chev) { width: 10px; height: 10px; color: var(--hx-dim); flex-shrink: 0; margin-left: 2px; }
  .scrim { position: absolute; inset: calc(env(safe-area-inset-top) + 24px) 0 0; z-index: 7; background: var(--hx-scrim); }
  .bufs { position: absolute; top: calc(env(safe-area-inset-top) + 24px); left: 0; right: 0; z-index: 8; max-height: 60%; overflow-y: auto; display: flex; flex-direction: column; background: var(--hx-bg); border-bottom: 1px solid var(--hx-border); }
  .bf { display: flex; align-items: stretch; height: var(--row-h); border-left: 2px solid transparent; }
  .bf.on { background: var(--hx-panel); border-left-color: var(--hx-accent); font-weight: 600; }
  .bf .nm { flex: 1; min-width: 0; display: flex; align-items: center; gap: 4px; padding: 0 8px; text-align: left; }
  .bf .x { width: 44px; color: var(--hx-muted); border-left: 1px solid var(--hx-surface); flex-shrink: 0; font-size: 11px; }
  .bf .x.warn { width: auto; padding: 0 10px; color: var(--hx-err); font-weight: 600; }
  .browse { height: var(--row-h); display: flex; align-items: center; justify-content: center; gap: 6px; color: var(--hx-accent); border-top: 1px solid var(--hx-border); }
  .note { padding: 6px 10px; font-size: 11px; }
  .mod { color: var(--hx-accent); font-weight: 600; margin-left: 4px; flex-shrink: 0; }
  .pv { height: 24px; display: flex; align-items: center; gap: 4px; padding: 0 8px; font-size: 11px; color: var(--hx-accent); border-left: 1px solid var(--hx-border); white-space: nowrap; }
  .br { height: 24px; display: flex; align-items: center; gap: 4px; padding: 0 6px; white-space: nowrap; font-size: 11px; color: var(--hx-fg); border-left: 1px solid var(--hx-border); }
  .br :global(.ico) { color: var(--hx-accent); }
  .c { color: var(--hx-warn); } .ab { display: inline-flex; align-items: center; color: var(--hx-muted); }
  .ab :global(.ico) { color: var(--hx-muted); }
</style>
