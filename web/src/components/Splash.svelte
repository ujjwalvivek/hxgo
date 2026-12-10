<script>
  // Start screen over the editor area: stays until something is written or a file is opened,
  // and never comes back once a session exists (ui.started lives in the PC's UI state).
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { ui } from '../lib/ui.svelte.js'
  let gone = $state(ui.started)
  const ready = $derived.by(() => { const v = editor.view; return !!v && (!!v.doc?.path || v.mode === 'insert' || (v.lines || []).some((l) => l.text)) })
  $effect(() => { if (ready) { ui.started = true; setTimeout(() => (gone = true), 200) } })
  $effect(() => { if (ui.started && !ready) gone = true })
  const failed = $derived(editor.conn === 'closed' || !!app.issue)
</script>

{#if !gone}
  <div class="splash" class:out={ready}>
    <img class="icon" src="/icons/mark-{ui.theme}.svg" alt="" width="64" height="64">
    <img class="word" src="/wordmark/{ui.theme}.svg" alt="hxgo" width="120">
    <div class="tag">modal editor, on the go</div>
    <div class="st" class:bad={failed}>
      {#if failed}{app.issue || 'server not reachable'} · <button onclick={() => { app.loadProjects(); editor.sock?.reconnect() }}>retry</button>
      {:else}<span class="bar"><span></span></span>{/if}
    </div>
  </div>
{/if}

<style>
  .splash { position: absolute; inset: 0; z-index: 3; pointer-events: none; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
    background: var(--hx-bg); transition: opacity .18s ease-out; }
  .splash.out { opacity: 0; pointer-events: none; }
  .icon { width: 64px; height: 64px; }
  .tag { font-size: 10px; color: var(--hx-muted); letter-spacing: .04em; margin-top: -4px; }
  .st { height: 20px; margin-top: 10px; font-size: 11px; color: var(--hx-muted); display: flex; align-items: center; }
  .st.bad { color: var(--hx-warn); }
  .st button { pointer-events: auto; color: var(--hx-accent); text-decoration: underline; margin-left: 4px; }
  .bar { display: block; width: 96px; height: 2px; background: var(--hx-surface); overflow: hidden; position: relative; }
  .bar span { position: absolute; top: 0; left: 0; width: 32px; height: 2px; background: var(--hx-accent); animation: slide 1s ease-in-out infinite alternate; }
  @keyframes slide { to { transform: translateX(64px) } }
</style>
