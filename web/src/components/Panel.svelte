<script>
  // Left panel (88%): Files and Git. Closed with ✕ or a tap on the dimmed editor.
  import { app } from '../lib/app.svelte.js'
  import Files from './Files.svelte'
  import Git from './Git.svelte'
  import { I } from '../lib/icons.js'
  const n = $derived(app.git[app.project]?.files?.length)
</script>

<button data-testid="scrim" class="scrim scrim-in" aria-label="Close panel" onclick={() => app.close()}></button>
<div class="panel" data-testid="panel-files">
  <div class="tabs">
    <button data-testid="tab-files" class:on={app.tab === 'files'} onclick={() => (app.tab = 'files')}><span class="ic">{I.files}</span>Files</button>
    <button data-testid="tab-git" class:on={app.tab === 'git'} onclick={() => { app.tab = 'git'; app.loadGit() }}><span class="ic">{I.git}</span>Git{#if n}<span class="badge">{n}</span>{/if}</button>
    <button data-testid="panel-close" class="x" onclick={() => app.close()} aria-label="Close">✕</button>
  </div>
  {#if app.tab === 'files'}<Files />{:else}<Git />{/if}
</div>

<style>
  .scrim { position: absolute; inset: 0; background: var(--hx-scrim); z-index: 5; }
  .panel { position: absolute; top: 0; bottom: 0; left: 0; width: 88%; z-index: 6; animation: inL .18s ease-out; background: var(--hx-surface);
    border-right: 1px solid var(--hx-rose); box-shadow: 8px 0 24px rgba(29, 9, 18, .55); padding: 0 4px max(4px, env(safe-area-inset-bottom)); display: flex; flex-direction: column; gap: 4px; font-size: 12px; }
  .tabs { display: flex; flex-shrink: 0; border-bottom: 1px solid var(--hx-border); }
  .tabs button { height: 28px; flex: 1; font-weight: 600; color: var(--hx-muted); border-bottom: 2px solid transparent; display: flex; align-items: center; justify-content: center; gap: 4px; }
  .badge { font-size: 10px; padding: 0 4px; line-height: 14px; background: var(--hx-accent-dk); color: var(--hx-fg); }
  .tabs button.on { color: var(--hx-fg); border-bottom-color: var(--hx-accent); background: linear-gradient(0deg, rgba(211,146,167,.12), transparent); }
  .tabs .x { flex: 0 0 34px; font-size: 14px; }
</style>
