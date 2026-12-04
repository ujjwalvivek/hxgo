<script>
  // Left panel (88%): Files and Git. Closed with the x or a tap on the dimmed editor.
  import { app } from '../lib/app.svelte.js'
  import Files from './Files.svelte'
  import Git from './Git.svelte'
  import Icon from './Icon.svelte'
  const n = $derived(app.git[app.project]?.files?.length)
</script>

<button data-testid="scrim" class="scrim scrim-in" aria-label="Close panel" onclick={() => app.close()}></button>
<div class="panel" data-testid="panel-files">
  <div class="tabs">
    <button data-testid="tab-files" class:on={app.tab === 'files'} onclick={() => (app.tab = 'files')}><Icon n="folder" />files</button>
    <button data-testid="tab-git" class:on={app.tab === 'git'} onclick={() => { app.tab = 'git'; app.loadGit() }}><Icon n="branch" />git{#if n}<span class="badge">{n}</span>{/if}</button>
    <button data-testid="panel-close" class="x" onclick={() => app.close()} aria-label="Close"><Icon n="times" /></button>
  </div>
  {#if app.tab === 'files'}<Files />{:else}<Git />{/if}
</div>

<style>
  .scrim { position: absolute; inset: 0; background: var(--hx-scrim); z-index: 5; }
  .panel { position: absolute; top: 0; bottom: 0; left: 0; width: 88%; z-index: 6; animation: inL .16s ease-out; background: var(--hx-bg);
    border-right: 1px solid var(--hx-accent); padding: 0 4px max(4px, env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 4px; font-size: 12px; }
  /* tabs read like a tmux window list: the active one is a solid block */
  .tabs { display: flex; flex-shrink: 0; height: 26px; margin: 0 -4px; border-bottom: 1px solid var(--hx-border); background: var(--hx-night); }
  .tabs button { height: 26px; padding: 0 12px; color: var(--hx-muted); display: flex; align-items: center; gap: 6px; border-right: 1px solid var(--hx-border); }
  .tabs button.on { background: var(--hx-accent); color: var(--ink); font-weight: 600; }
  .badge { font-size: 10px; font-weight: 600; color: var(--hx-warn); }
  .tabs button.on .badge { color: var(--ink); }
  .tabs .x { margin-left: auto; width: 34px; padding: 0; justify-content: center; border-right: 0; border-left: 1px solid var(--hx-border); }
</style>
