<script>
  // Full-screen terminal, slides up from the bottom. Default view: command blocks
  // (✓/✗, long output folded, error lines open the file). "raw" shows xterm itself,
  // which is forced while a program uses the alternate screen.
  import { term, refs } from '../lib/term.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { focusKeyboard, keep } from '../lib/keyboard.js'
  import { I } from '../lib/icons.js'
  let { shown } = $props()

  let xel = $state(), list = $state()
  let menu = $state(false)
  let now = $state(performance.now())
  $effect(() => { if (xel) return term.mount(xel) })
  $effect(() => { if (shown) { term.start(app.project); term.refit() } })
  $effect(() => { if (!shown) return; const t = setInterval(() => (now = performance.now()), 500); return () => clearInterval(t) })

  const showRaw = $derived(term.raw || term.alt)
  const view = $derived.by(() => {
    term.tick; term.blocks
    return term.blocks.map((b) => {
      const lines = term.lines(b)
      const fails = b.exit != null && b.exit !== 0
      const r = []
      for (const l of lines) for (const x of refs(l)) { const w = term.wirePath(x.file, b.cwd); if (w && !r.some((y) => y.w === w && y.line === x.line)) r.push({ ...x, w }) }
      return { b, lines, fails, refs: r.slice(0, 3) }
    })
  })
  const prompt = $derived.by(() => { term.tick; return term.cursorLine() })
  const running = $derived(term.blocks.at(-1)?.exit == null && term.blocks.length > 0)

  // stay pinned to the bottom as output arrives
  $effect(() => { view; prompt; if (list && !showRaw) queueMicrotask(() => (list.scrollTop = list.scrollHeight)) })

  const dur = (b) => { const ms = (b.t1 || now) - b.t0; return ms < 5 ? '' : ms < 1000 ? `${Math.round(ms)}ms` : ms < 60000 ? `${(ms / 1000).toFixed(1)}s` : `${Math.floor(ms / 60000)}m${Math.round((ms % 60000) / 1000)}s` }
  const ERR = /error|fail|panic|exception|traceback|not found|denied|✗|\bE\d{4}\b/i
  function preview(v) {
    if (v.b.open || v.lines.length <= 5) return { show: v.lines, folded: 0 }
    if (v.b.exit == null) return { show: v.lines.slice(-8), folded: v.lines.length - 8 }
    if (v.fails) { const e = v.lines.filter((l) => ERR.test(l)).slice(0, 4); return { show: e.length ? e : v.lines.slice(-3), folded: v.lines.length - (e.length || 3) } }
    return { show: v.lines.slice(-2), folded: v.lines.length - 2 }
  }
  const toggle = (b) => { b.open = !b.open; term.blocks = [...term.blocks] }
  const openRef = (r) => app.openFile(r.w, r.line - 1)
  const tapType = () => focusKeyboard(term.sink)
  const chips = $derived.by(() => { term.blocks; app.project; const h = term.history(); return [...h, ...['git status', 'ls', 'cls'].filter((c) => !h.includes(c))].slice(0, 10) })
  const keys = [['Esc', () => term.sink.key('Escape')], ['Ctrl', () => (term.ctrl = !term.ctrl)], ['Tab', () => term.sink.key('Tab')],
    ['↑', () => term.sink.key('Up')], ['↓', () => term.sink.key('Down')], ['←', () => term.sink.key('Left')], ['→', () => term.sink.key('Right')],
    ['^C', () => term.send('\x03')], ['|', () => term.send('|')], ['~', () => term.send('~')], ['-', () => term.send('-')], ['/', () => term.send('/')], ['$', () => term.send('$')]]
  const title = $derived.by(() => {
    const i = term.shells.findIndex((s) => s.id === term.id)
    return `pwsh · ${app.project || 'root'} · shell ${i >= 0 ? i + 1 : term.id}${term.shells.length > 1 ? ` of ${term.shells.length}` : ''}`
  })
</script>

<div class="term" data-testid="panel-term" class:shown aria-hidden={!shown}>
  <div class="head">
    <button class="ttl ell" onclick={() => (menu = !menu)}><span class="ic acc">{I.term}</span>{title} {menu ? '▴' : '▾'}{#if term.conn !== 'open'} <span class="warn">· offline</span>{/if}</button>
    <button class="hb" class:on={showRaw} onclick={() => (term.raw = !term.raw)} disabled={term.alt}>{showRaw ? 'blocks' : 'raw'}</button>
    <button data-testid="term-close" class="hb back" onclick={() => app.close()}>‹ Editor</button>
  </div>
  {#if menu}
    <div class="menu">
      {#each term.shells as s, i}
        <button class:on={s.id === term.id} onclick={() => { term.switchTo(s.id); menu = false }}><span class="ell">{i + 1}. {s.title || `pwsh · ${s.project || 'root'}`}</span>{#if s.alive === false}<span class="dim">exited</span>{/if}</button>
      {/each}
      <div class="mrow"><button onclick={() => { term.newShell(); menu = false }}>+ new shell</button><button class="kill" onclick={() => { term.kill(); menu = false }}>kill this shell</button></div>
    </div>
  {/if}

  <div class="body">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="xt" class:vis={showRaw} bind:this={xel} onclick={tapType}></div>
    {#if !showRaw}
      <div class="blocks" bind:this={list}>
        {#if !view.length}<div class="dim hint">{term.conn === 'open' ? 'commands you run show up here as blocks' : 'connecting to the shell…'}</div>{/if}
        {#each view as v (v.b.id)}
          {@const p = preview(v)}
          <div class="blk" data-testid="term-block" data-status={v.b.exit == null ? 'running' : v.fails ? 'err' : 'ok'} class:bad={v.fails} class:live={v.b.exit == null}>
            <button class="bh" onclick={() => toggle(v.b)}>
              <span class="cmd ell"><span class="dim">PS›</span> {v.b.cmd || '(command)'}</span>
              {#if v.b.exit == null}<span class="run"><span class="ic spin">{I.spin}</span>{dur(v.b)}</span>
              {:else if v.fails}<span class="no"><span class="ic">{I.times}</span>exit {v.b.exit}{dur(v.b) ? ` · ${dur(v.b)}` : ''}</span>
              {:else}<span class="ok"><span class="ic">{I.check}</span>{dur(v.b)}</span>{/if}
            </button>
            {#if p.show.length}<pre class="out">{p.show.join('\n')}</pre>{/if}
            {#if p.folded > 0}<button class="fold" onclick={() => toggle(v.b)}>{v.b.open ? '▴ fold' : `▸ ${p.folded} more lines`}</button>{/if}
            {#each v.refs as r}<button data-testid="term-ref" class="ref" onclick={() => openRef(r)}><span class="ic">{I.files}</span>{r.w.split('/').slice(1).join('/')}:{r.line}{r.col ? `:${r.col}` : ''} — open</button>{/each}
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if !showRaw}
    <div class="chips"><span class="hic">{I.history}</span>{#each chips as c}<button data-testid="term-chip" class="key" onpointerdown={keep} onclick={() => term.run(c)}>{c}</button>{/each}</div>
    <div class="prow">
      <button class="prompt" data-testid="term-input" onpointerdown={keep} onclick={tapType}>
        <span class="pl">{prompt[0]}</span><span class="caret"></span><span class="pr">{prompt[1]}</span>
        {#if running}<span class="spin">running</span>{/if}
      </button>
      <button class="run key hot" data-testid="term-run" onpointerdown={keep} onclick={() => term.sink.key('Enter')} aria-label="Run">↵</button>
    </div>
  {/if}
  <div class="keys">{#each keys as [l, f]}<button class="key" class:on={l === 'Ctrl' && term.ctrl} onpointerdown={keep} onclick={f}>{l}</button>{/each}</div>
</div>

<style>
  .term { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-night); color: var(--hx-fg);
    transform: translateY(100%); visibility: hidden; transition: transform .2s ease-out, visibility 0s .2s; font-size: 11px; }
  .term.shown { transform: none; visibility: visible; transition: transform .2s ease-out; }
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: center; border-bottom: 1px solid var(--hx-border); background: linear-gradient(180deg, #2A0E1A, var(--hx-night)); }
  .ttl { flex: 1; text-align: left; height: 26px; padding-left: 6px; color: var(--hx-muted); }
  .warn { color: var(--hx-warn); }
  .hb { height: 26px; padding: 0 8px; color: var(--hx-muted); } .hb.on { color: var(--hx-accent); }
  .back { color: var(--hx-accent); font-weight: 600; font-size: 12px; }
  .menu { flex-shrink: 0; display: flex; flex-direction: column; background: var(--hx-surface); border-bottom: 1px solid var(--hx-accent); }
  .menu button { height: var(--row-h); padding: 0 10px; text-align: left; display: flex; justify-content: space-between; gap: 8px; }
  .menu button.on { color: var(--hx-accent); font-weight: 600; background: var(--hx-panel); }
  .mrow { display: flex; } .mrow button { flex: 1; color: var(--hx-accent); } .mrow .kill { color: var(--hx-err); }
  .body { flex: 1; min-height: 0; position: relative; overflow: hidden; }
  .xt { position: absolute; inset: 2px 9px; visibility: hidden; overflow: hidden; cursor: pointer; }
  .xt.vis { visibility: visible; }
  .blocks { position: absolute; inset: 0; overflow-y: auto; overflow-x: hidden; padding: 3px 3px 2px; display: flex; flex-direction: column; gap: 2px; }
  .hint { padding: 12px 4px; }
  .blk { background: var(--hx-bg); border: 1px solid #2E1019; border-left: 2px solid var(--hx-add); animation: fade .15s; display: flex; flex-direction: column; flex-shrink: 0; min-width: 0; }
  .blk.bad { border-left-color: var(--hx-err); background: linear-gradient(90deg, rgba(242,135,159,.07), transparent 40%), var(--hx-bg); }
  .blk.live { border-left-color: var(--hx-warn); }
  .hic { flex-shrink: 0; align-self: center; color: var(--hx-dim); padding: 0 2px; }
  .bh { display: flex; justify-content: space-between; gap: 8px; padding: 2px 5px; text-align: left; min-height: 20px; }
  .cmd { font-weight: 600; } .ok .ic, .no .ic, .run .ic { margin-right: 2px; } .ok { color: var(--hx-add); white-space: nowrap; } .no { color: var(--hx-err); white-space: nowrap; } .run { color: var(--hx-warn); white-space: nowrap; }
  .out { margin: 0; padding: 0 5px 2px; font: inherit; line-height: 15px; color: #D9B6C1; white-space: pre-wrap; word-break: break-all; overflow-wrap: anywhere; min-width: 0; }
  .fold { text-align: left; padding: 0 5px 2px; color: var(--hx-muted); }
  .ref { text-align: left; padding: 1px 5px 3px; color: var(--hx-accent); text-decoration: underline; text-underline-offset: 2px; overflow-wrap: anywhere; }
  .chips { flex-shrink: 0; display: flex; gap: var(--gap); padding: 2px 3px; overflow-x: auto; }
  .chips button { flex-shrink: 0; height: 26px; padding: 0 8px; white-space: nowrap; }
  .prow { flex-shrink: 0; display: flex; gap: var(--gap); margin: 0 3px 2px; }
  .run { width: var(--key-h); flex-shrink: 0; font-size: 15px; font-weight: 600; }
  .prompt:focus-within, .prompt:active { border-color: var(--hx-accent); }
  .prompt { flex: 1; min-width: 0; min-height: 28px; padding: 5px 6px; background: var(--hx-bg); border: 1px solid var(--hx-border); text-align: left;
    white-space: pre-wrap; word-break: break-all; line-height: 16px; position: relative; font-size: 12px; }
  .caret { display: inline-block; width: 2px; height: 14px; margin: 0 -1px; vertical-align: -2px; background: var(--hx-accent); }
  .pr { color: var(--hx-fg); } .pl { color: var(--hx-fg); }
  .spin { position: absolute; right: 6px; top: 7px; color: var(--hx-warn); font-size: 10px; }
  .keys { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; background: var(--hx-bg); border-top: 1px solid var(--hx-border); }
  .keys button { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 6px; font-size: 12px; }
  .keys button.on { background: linear-gradient(180deg, #964A65, #843D57); border-color: var(--hx-accent); }
  :global(.xterm) { height: 100%; } :global(.xterm .xterm-viewport) { background: transparent !important; overflow-y: auto !important; }
  :global(.xterm .xterm-screen) { max-width: 100%; }
</style>
