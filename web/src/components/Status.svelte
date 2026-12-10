<script>
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import Icon from './Icon.svelte'
  import { api, qs } from '../lib/api.js'
  let { prompt = $bindable(null) } = $props()
  const v = $derived(editor.view)
  const st = $derived(v?.status || {})
  let now = $state(Date.now())
  $effect(() => { const t = setInterval(() => (now = Date.now()), 1000); return () => clearInterval(t) })
  const flash = $derived(editor.msg && now - editor.msg.at < 6000 ? editor.msg : null)
  // blame for the cursor's line, as "author · when · subject": shown for a plain cursor, while the
  // selection's node name ("sel: closure") takes over once something is selected
  let blame = $state('')
  const selected = $derived((v?.sels || []).length > 1 || (v?.sels || []).some((r) => r.to - r.from > 1))
  const line = $derived(Number((st.pos || '').split(':')[0]) || 0)
  let bt = 0
  $effect(() => {
    const d = v?.doc, l = line
    clearTimeout(bt)
    if (!d?.path || d.modified || !l || !d.path.includes('/')) { blame = ''; return }
    const [project, ...rest] = d.path.split('/')
    bt = setTimeout(async () => {
      try { const r = await api('/api/git/blame?' + qs({ project, path: rest.join('/'), line: l })); blame = r.blame ? `${r.blame.author} · ${r.blame.when} · ${r.blame.summary}` : '' } catch { blame = '' }
    }, 350)
  })
  const text = $derived(flash?.text || st.msg || (selected && st.sel ? `sel: ${st.sel}` : blame || (st.sel ? `sel: ${st.sel}` : '')))
  const isBlame = $derived(!flash && !st.msg && !selected && !!blame)
  const level = $derived(flash?.level || 'info')
  // language server for this buffer: {name, state: starting|ready|error|none, detail, progress} from the engine
  const lsp = $derived(st.lsp || null)
  const STATE = { ready: 'ready', starting: 'starting', error: 'failed', none: 'not installed' }
  let lspOpen = $state(false)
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
    {#if lspOpen}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="lspd" data-testid="lsp-detail" onclick={() => (lspOpen = false)}>
        <div class="row"><span class="cap">language server</span><Icon n="times" size="11px" /></div>
        {#if lsp}
          <div class="row"><b>{lsp.name || 'none'}</b><span class="st st-{lsp.state}">{STATE[lsp.state] || lsp.state}</span></div>
          {#if lsp.progress}<div class="d">{lsp.progress}</div>{/if}
          {#if lsp.detail}<div class="d" class:code={lsp.state === 'none'}>{lsp.detail}</div>{/if}
        {:else}
          <div class="d">{v?.doc?.lang ? `no language server for ${v.doc.lang}` : 'scratch buffer, no language server'}</div>
        {/if}
        <div class="row cnt"><span class="e"><Icon n="err" size="10px" />{st.diags?.e || 0} errors</span><span class="w"><Icon n="warn" size="10px" />{st.diags?.w || 0} warnings</span></div>
      </div>
    {/if}
    <span data-testid="status-mode" class="mode" class:ins={v?.mode === 'insert'} class:sel={v?.mode === 'select'}>{v?.mode === 'insert' ? 'INS' : v?.mode === 'select' ? 'SEL' : 'NOR'}</span>
    <span class="ell msg {level}" class:blame={isBlame} data-testid="status-msg">{#if flash}<Icon n={level === 'error' ? 'err' : level === 'warn' ? 'warn' : 'check'} size="11px" />{/if}{text}</span><span class="vh" data-testid="status-sel">{st.sel || ''}</span>
    {#if lag}<span class="seg pend" data-testid="pending" title="edits waiting for the PC"><Icon n="ring" size="10px" spin={editor.conn === 'open'} />{editor.pending}</span>{/if}
    {#if st.sels > 1}<span class="seg acc">{st.sels} sel</span>{/if}
    {#if v?.doc?.lang || lsp}
      <button class="seg lsp" data-testid="lsp" data-state={lsp?.state || 'unknown'} onclick={() => (lspOpen = !lspOpen)}>
        {#if lsp?.state === 'ready'}<span class="dot ok"></span>{:else if lsp?.state === 'starting'}<Icon n="spin" spin size="10px" class="w" />{:else if lsp?.state === 'error'}<Icon n="err" size="10px" class="e" />{:else if lsp}<span class="dot none"></span>{/if}
        <span class="dim">{v?.doc?.lang || lsp?.name}</span>
        {#if st.diags?.e}<span class="e"><Icon n="err" size="10px" />{st.diags.e}</span>{/if}
        {#if st.diags?.w}<span class="w"><Icon n="warn" size="10px" />{st.diags.w}</span>{/if}
      </button>
    {/if}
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
  .status { position: relative; }
  .lsp { gap: 5px; }
  .lsp .e, .lsp .w { display: inline-flex; align-items: center; gap: 2px; }
  .lsp :global(.e) { color: var(--hx-err); } .lsp :global(.w) { color: var(--hx-warn); }
  .dot { display: inline-block; width: 6px; height: 6px; }
  .dot.ok { background: var(--hx-add); } .dot.none { border: 1px solid var(--hx-dim); }
  .lspd { position: absolute; right: 0; bottom: 100%; z-index: 6; width: min(300px, 92vw); display: flex; flex-direction: column; gap: 5px; padding: 0 8px 8px;
    background: var(--hx-night); border: 1px solid var(--hx-border); border-left: 3px solid var(--hx-accent); }
  .lspd .row { display: flex; align-items: center; justify-content: space-between; gap: 8px; min-height: 22px; }
  .lspd b { font-weight: 600; font-size: 12px; }
  .st { font-size: 10px; } .st-ready { color: var(--hx-add); } .st-starting { color: var(--hx-warn); } .st-error { color: var(--hx-err); } .st-none { color: var(--hx-muted); }
  .d { font-size: 11px; line-height: 16px; color: var(--hx-muted); overflow-wrap: anywhere; white-space: pre-wrap; }
  .d.code { color: var(--hx-fg); background: var(--hx-bg); padding: 4px 6px; }
  .lspd .cnt { justify-content: flex-start; gap: 12px; font-size: 11px; } .cnt span { display: inline-flex; align-items: center; gap: 3px; }
  .cnt .e { color: var(--hx-err); } .cnt .w { color: var(--hx-warn); }
  .e { color: var(--hx-err); } .w { color: var(--hx-warn); }
  .off { height: 20px; display: flex; align-items: center; gap: 4px; padding: 0 7px; color: var(--ink); background: var(--hx-warn); font-weight: 600; white-space: nowrap; }
  .prompt { flex-shrink: 0; display: flex; align-items: center; height: 30px; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .pfx { width: 26px; align-self: stretch; display: grid; place-items: center; background: var(--hx-accent); color: var(--ink); font-weight: 700; font-size: 14px; margin-right: 6px; }
  .prompt input { flex: 1; min-width: 0; height: 30px; border: 0; background: transparent; outline: none; padding: 0; }
  .x { width: 34px; height: 30px; color: var(--hx-muted); display: grid; place-items: center; }
  .chips { flex-shrink: 0; display: flex; gap: var(--gap); padding: 2px; overflow-x: auto; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .chips button { flex-shrink: 0; height: 28px; padding: 0 10px; background: var(--hx-surface); color: var(--hx-fg); }
  .chips button::before { content: ':'; color: var(--hx-muted); }
  .msg.blame { color: var(--hx-muted); font-size: 10.5px; }
</style>
