<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import Icon from './Icon.svelte'
  let { prompt = $bindable(null) } = $props()
  const v = $derived(editor.view)
  const st = $derived(v?.status || {})
  let now = $state(Date.now())
  $effect(() => { const t = setInterval(() => (now = Date.now()), 1000); return () => clearInterval(t) })
  const flash = $derived(editor.msg && now - editor.msg.at < 6000 ? editor.msg : null)
  const text = $derived(flash?.text || st.msg || (st.sel ? `sel: ${st.sel}` : ''))
  const level = $derived(flash?.level || 'info')
  // edits not yet acked: shown only once they've waited a moment, so normal typing stays quiet
  const lag = $derived(editor.pending > 0 && (editor.conn !== 'open' || now - editor.pendingAt > 1200))

  let input = $state(''), el = $state()
  $effect(() => { if (prompt) { input = ''; el?.focus() } })
  function submit() {
    const s = input.trim()
    if (prompt === '/' && s) editor.search(s)
    else if (prompt === ':' && s) { if (s === 'ls' || s === 'buffers') editor.listBuffers(); else editor.command(s) }
    prompt = null
  }
  const chips = ['w', 'wq', 'q', 'q!', 'reload', 'ls', 'new']
</script>

{#if prompt}
  {#if prompt === ':'}
    <div class="chips">{#each chips as c}<button data-testid="cmd-chip" onpointerdown={(e) => e.preventDefault()} onclick={() => { input = c; submit() }}>{c}</button>{/each}</div>
  {/if}
  <form class="prompt" onsubmit={(e) => { e.preventDefault(); submit() }}>
    <span class="pfx">{prompt}</span>
    <input data-testid={prompt === '/' ? 'searchline' : 'cmdline'} bind:this={el} bind:value={input} autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint={prompt === '/' ? 'search' : 'go'}
      placeholder={prompt === '/' ? 'regex' : 'w · q · 42 · e path'} onkeydown={(e) => e.key === 'Escape' && (prompt = null)}>
    <button type="button" class="x" onclick={() => (prompt = null)} aria-label="Cancel"><Icon n="times" /></button>
  </form>
{:else}
  <div class="status">
    <span data-testid="status-mode" class="mode" class:ins={v?.mode === 'insert'} class:sel={v?.mode === 'select'}>{v?.mode === 'insert' ? 'INS' : v?.mode === 'select' ? 'SEL' : 'NOR'}</span>
    <span class="ell msg {level}" data-testid="status-msg">{#if flash}<Icon n={level === 'error' ? 'err' : level === 'warn' ? 'warn' : 'check'} size="11px" />{/if}{text}</span><span class="vh" data-testid="status-sel">{st.sel || ''}</span>
    {#if lag}<span class="seg pend" data-testid="pending" title="edits waiting for the PC"><Icon n="ring" size="10px" spin={editor.conn === 'open'} />{editor.pending}</span>{/if}
    {#if st.sels > 1}<span class="seg acc">{st.sels} sel</span>{/if}
    {#if st.diags?.e}<span class="seg e"><Icon n="err" size="10px" />{st.diags.e}</span>{/if}
    {#if st.diags?.w}<span class="seg w"><Icon n="warn" size="10px" />{st.diags.w}</span>{/if}
    {#if v?.doc?.lang}<span class="seg dim">{v.doc.lang}</span>{/if}
    <span class="seg pos" data-testid="status-pos">{st.pos || '1:1'}</span>
    <button onclick={() => { app.loadProjects(); editor.sock?.reconnect() }} class="off" class:vh={editor.conn === 'open'} data-testid="conn" data-state={editor.conn === 'open' ? 'open' : 'closed'}><Icon n={editor.conn === 'connecting' ? 'spin' : 'refresh'} spin={editor.conn === 'connecting'} size="11px" />offline</button>
  </div>
{/if}

<style>
  /* Helix statusline. The mode block is the only place the mode colour appears. */
  .status { flex-shrink: 0; height: 20px; display: flex; align-items: center; font-size: 11px; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .mode { height: 20px; line-height: 20px; padding: 0 8px; font-weight: 700; letter-spacing: .08em; background: var(--m); color: var(--ink); }
  .msg { flex: 1; padding: 0 7px; color: var(--hx-muted); display: flex; align-items: center; gap: 4px; } .msg.warn { color: var(--hx-warn); } .msg.error { color: var(--hx-err); }
  .seg { height: 20px; display: flex; align-items: center; gap: 3px; padding: 0 7px; border-left: 1px solid var(--hx-border); white-space: nowrap; }
  .pos { color: var(--hx-fg); font-weight: 600; min-width: 46px; justify-content: center; }
  .pend { color: var(--hx-warn); }
  .e { color: var(--hx-err); } .w { color: var(--hx-warn); }
  .off { height: 20px; display: flex; align-items: center; gap: 4px; padding: 0 7px; color: var(--ink); background: var(--hx-warn); font-weight: 600; white-space: nowrap; }
  .prompt { flex-shrink: 0; display: flex; align-items: center; height: 30px; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .pfx { width: 26px; align-self: stretch; display: grid; place-items: center; background: var(--hx-accent); color: var(--ink); font-weight: 700; font-size: 14px; margin-right: 6px; }
  .prompt input { flex: 1; min-width: 0; height: 30px; border: 0; background: transparent; outline: none; padding: 0; }
  .x { width: 34px; height: 30px; color: var(--hx-muted); display: grid; place-items: center; }
  .chips { flex-shrink: 0; display: flex; gap: var(--gap); padding: 2px; overflow-x: auto; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .chips button { flex-shrink: 0; height: 28px; padding: 0 10px; background: var(--hx-surface); color: var(--hx-fg); }
  .chips button::before { content: ':'; color: var(--hx-muted); }
</style>
