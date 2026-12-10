<script>
  // Full-screen terminal, slides up from the bottom. Default view: command blocks
  // (✓/✗, long output folded, error lines open the file). "raw" shows xterm itself,
  // which is forced while a program uses the alternate screen.
  import { term, refs } from '../lib/term.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { focusKeyboard, keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  import { fileIcon } from '../lib/icons.js'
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
  // (after layout: a microtask ran before the new block had its height, leaving the last lines cut off)
  $effect(() => { view; prompt; if (list && !showRaw) requestAnimationFrame(() => requestAnimationFrame(() => list && (list.scrollTop = list.scrollHeight))) })

  const dur = (b) => { const ms = (b.t1 || now) - b.t0; return ms < 5 ? '' : ms < 1000 ? `${Math.round(ms)}ms` : ms < 60000 ? `${(ms / 1000).toFixed(1)}s` : `${Math.floor(ms / 60000)}m${Math.round((ms % 60000) / 1000)}s` }
  const ERR = /error|fail|panic|exception|traceback|not found|denied|✗|\bE\d{4}\b/i
  function preview(v) {
    if (v.b.open || v.lines.length <= 5) return { show: v.lines, folded: 0 }
    if (v.b.exit == null) return { show: v.lines.slice(-8), folded: v.lines.length - 8 }
    if (v.fails) { const e = v.lines.filter((l) => ERR.test(l)).slice(0, 4); return { show: e.length ? e : v.lines.slice(-3), folded: v.lines.length - (e.length || 3) } }
    // a finished command shows its output whole when it's short (ls, git status), else the tail
    if (v.lines.length <= 16) return { show: v.lines, folded: 0 }
    return { show: v.lines.slice(-8), folded: v.lines.length - 8 }
  }
  const toggle = (b) => { b.open = !b.open; term.blocks = [...term.blocks] }
  const openRef = (r) => app.openFile(r.w, r.line - 1, r.col)
  const tapType = () => focusKeyboard(term.sink)
  const chips = $derived.by(() => { term.blocks; app.project; const h = term.history(); return [...h, ...['git status', 'ls', 'cls'].filter((c) => !h.includes(c))].slice(0, 10) })
  const keys = [['esc', () => term.sink.key('Escape')], ['ctrl', () => (term.ctrl = !term.ctrl)], ['@tab', () => term.sink.key('Tab')],
    ['@up', () => term.sink.key('Up')], ['@down', () => term.sink.key('Down')], ['@left', () => term.sink.key('Left')], ['@right', () => term.sink.key('Right')],
    ['C-c', () => term.send('\x03')], ['paste', () => term.pasteClipboard()], ['|', () => term.send('|')], ['~', () => term.send('~')], ['-', () => term.send('-')], ['/', () => term.send('/')], ['$', () => term.send('$')]]
  const title = $derived.by(() => {
    const i = term.shells.findIndex((s) => s.id === term.id)
    return `${term.shellName()} · ${app.project || 'root'} · shell ${i >= 0 ? i + 1 : term.id}${term.shells.length > 1 ? ` of ${term.shells.length}` : ''}`
  })
</script>

<div class="term" data-testid="panel-term" class:shown aria-hidden={!shown}>
  <div class="head">
    <button class="ttl ell" onclick={() => (menu = !menu)}><Icon n="term" class="acc" /><span class="ell">{title}</span><Icon n={menu ? 'chevDown' : 'chev'} class="chev" />{#if term.conn !== 'open'}<span class="warn">offline</span>{/if}</button>
    <button class="hb" class:on={showRaw} onclick={() => (term.raw = !term.raw)} disabled={term.alt}>{showRaw ? 'blocks' : 'raw'}</button>
    <button data-testid="term-close" class="hb back" onclick={() => app.close()}><Icon n="left" />editor</button>
  </div>
  {#if menu}
    <div class="menu">
      {#each term.shells as s, i}
        <button class:on={s.id === term.id} onclick={() => { term.switchTo(s.id); menu = false }}><span class="ell"><b class="ix">{i + 1}</b>{s.title || `${term.shellName()} · ${s.project || 'root'}`}{#if s.name}<span class="dim nm"> · {s.name}</span>{/if}</span>{#if s.alive === false}<span class="dim">exited</span>{/if}</button>
      {/each}
      <div class="mrow"><button onclick={() => { term.newShell(); menu = false }}><Icon n="plus" />new shell</button><button class="kill" onclick={() => { term.kill(); menu = false }}>kill this shell</button></div>
    </div>
  {/if}

  <div class="body">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    {#if showRaw}<div class="tapz" data-testid="term-tap" onpointerdown={keep} onclick={tapType}></div>{/if}
    <div class="xt" class:vis={showRaw} bind:this={xel}></div>
    {#if !showRaw}
      <div class="blocks" bind:this={list}>
        {#if !view.length}<div class="dim hint">{term.conn === 'open' ? 'commands you run show up here as blocks' : 'connecting to the shell…'}</div>{/if}
        {#each view as v (v.b.id)}
          {@const p = preview(v)}
          <div class="blk" data-testid="term-block" data-status={v.b.exit == null ? 'running' : v.fails ? 'err' : 'ok'} class:bad={v.fails} class:live={v.b.exit == null}>
            <button class="bh" onpointerdown={keep} onclick={() => toggle(v.b)}>
              <span class="cmd ell"><Icon n="chev" class="pc" />{v.b.cmd || '(command)'}</span>
              {#if v.b.exit == null}<span class="run"><Icon n="spin" spin />{dur(v.b)}</span>
              {:else if v.fails}<span class="no"><Icon n="times" />exit {v.b.exit}{dur(v.b) ? ` · ${dur(v.b)}` : ''}</span>
              {:else}<span class="ok"><Icon n="check" />{dur(v.b)}</span>{/if}
            </button>
            {#if p.show.length}<pre class="out" style="font-size:{term.fontSize}px">{p.show.join('\n')}</pre>{/if}
            {#if p.folded > 0}<button class="fold" onpointerdown={keep} onclick={() => toggle(v.b)}>{v.b.open ? 'fold' : `+${p.folded} lines`}</button>{/if}
            {#each v.refs as r}<button data-testid="term-ref" class="ref" onclick={() => openRef(r)}><Icon n={fileIcon(r.w)[0]} />{r.w.split('/').slice(1).join('/')}:{r.line}{r.col ? `:${r.col}` : ''}<span class="go">open</span></button>{/each}
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if !showRaw}
    <div class="chips"><Icon n="history" class="hic" />{#each chips as c}<button data-testid="term-chip" class="key" onpointerdown={keep} onclick={() => term.run(c)}>{c}</button>{/each}</div>
    <div class="prow">
      <button class="prompt" data-testid="term-input" onpointerdown={keep} onclick={tapType}>
        <span class="pl">{prompt[0]}</span><span class="caret"></span><span class="pr">{prompt[1]}</span>
        {#if running}<span class="runl">running</span>{/if}
      </button>
      <button class="run key hot" data-testid="term-run" onpointerdown={keep} onclick={() => term.sink.key('Enter')} aria-label="Run"><Icon n="ret" /></button>
    </div>
  {/if}
  <div class="keys">{#each keys as [l, f]}<button class="key" class:on={l === 'ctrl' && term.ctrl} onpointerdown={keep} onclick={f}>{#if l[0] === '@'}<Icon n={l.slice(1)} />{:else}{l}{/if}</button>{/each}</div>
</div>

<style>
  .term { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-night); color: var(--hx-fg);
    transform: translateY(100%); visibility: hidden; transition: transform .18s ease-out, visibility 0s .18s; font-size: 11px; }
  .term.shown { transform: none; visibility: visible; transition: transform .18s ease-out; }
  /* sheet header: a tab block for the sheet, then plain controls split by hairlines */
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: stretch; border-bottom: 1px solid var(--hx-border); border-top: 1px solid var(--hx-accent); }
  .ttl { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; text-align: left; padding: 0 8px; color: var(--hx-fg); }
  .ttl :global(.acc) { color: var(--hx-accent); } .ttl :global(.chev) { width: 10px; height: 10px; color: var(--hx-dim); }
  .warn { color: var(--hx-warn); }
  .hb { display: flex; align-items: center; gap: 4px; padding: 0 10px; color: var(--hx-muted); border-left: 1px solid var(--hx-border); } .hb.on { color: var(--hx-accent); }
  .back { color: var(--ink); background: var(--hx-accent); font-weight: 600; font-size: 12px; border-left: 0; }
  .menu { flex-shrink: 0; display: flex; flex-direction: column; background: var(--hx-bg); border-bottom: 1px solid var(--hx-border); }
  .menu button { height: var(--row-h); padding: 0 10px 0 0; text-align: left; display: flex; align-items: center; justify-content: space-between; gap: 8px; border-left: 2px solid transparent; }
  .ix { display: inline-block; width: 22px; text-align: center; color: var(--hx-muted); font-weight: 600; }
  .menu button.on { font-weight: 600; background: var(--hx-panel); border-left-color: var(--hx-accent); }
  .mrow { display: flex; border-top: 1px solid var(--hx-border); } .mrow button { flex: 1; justify-content: center; color: var(--hx-accent); } .mrow .kill { color: var(--hx-err); border-left: 1px solid var(--hx-border); }
  .body { flex: 1; min-height: 0; position: relative; overflow: hidden; }
  /* same text width as a block's output (blocks 3px + rail 2px + out 6px on the left, 3px + 6px on
     the right), so a line that fills the shell's width fits the block too and box tables stay whole */
  .xt { position: absolute; inset: 2px 9px 2px 11px; visibility: hidden; overflow: hidden; pointer-events: none; }
  .tapz { position: absolute; inset: 0; z-index: 1; cursor: pointer; }
  .xt.vis { visibility: visible; }
  .blocks { position: absolute; inset: 0; overflow-y: auto; overflow-x: hidden; padding: 4px 3px 2px; display: flex; flex-direction: column; gap: 6px; }
  .hint { padding: 12px 4px; }
  /* a block is a rail in its status colour: green done, red failed, amber running */
  .blk { border-left: 2px solid var(--hx-add); display: flex; flex-direction: column; flex-shrink: 0; min-width: 0; }
  .blk.bad { border-left-color: var(--hx-err); }
  .blk.live { border-left-color: var(--hx-warn); }
  .chips :global(.hic) { flex-shrink: 0; align-self: center; color: var(--hx-dim); margin: 0 3px; }
  .bh { display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 0 5px 0 4px; text-align: left; min-height: 20px; background: var(--hx-bg); }
  .cmd { font-weight: 600; display: flex; align-items: center; gap: 3px; } .cmd :global(.pc) { width: 10px; height: 10px; color: var(--hx-accent); }
  .ok, .no, .run { display: inline-flex; align-items: center; gap: 3px; white-space: nowrap; font-size: 10px; }
  .ok { color: var(--hx-add); } .no { color: var(--hx-err); font-weight: 600; } .run { color: var(--hx-warn); }
  .out { margin: 0; padding: 2px 6px 2px; font: inherit; line-height: 15px; color: var(--hx-out); white-space: pre-wrap; word-break: break-all; overflow-wrap: anywhere; min-width: 0; }
  .fold { text-align: left; padding: 0 6px 2px; color: var(--hx-muted); font-size: 10px; }
  .ref { display: flex; align-items: center; gap: 5px; text-align: left; padding: 2px 6px 3px; color: var(--hx-accent); overflow-wrap: anywhere; }
  .ref .go { margin-left: auto; padding: 0 6px; font-size: 10px; color: var(--ink); background: var(--hx-accent); }
  .chips { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; border-top: 1px solid var(--hx-border); }
  .chips button { flex-shrink: 0; height: 26px; padding: 0 8px; white-space: nowrap; }
  .prow { flex-shrink: 0; display: flex; gap: var(--gap); margin: 0 3px 3px; }
  .run.key { width: var(--key-h); display: grid; place-items: center; }
  .prompt { flex: 1; min-width: 0; min-height: 28px; padding: 5px 6px; background: var(--hx-bg); border: 1px solid var(--hx-border); border-left: 2px solid var(--hx-accent); text-align: left;
    white-space: pre-wrap; word-break: break-all; line-height: 16px; position: relative; font-size: 12px; }
  .prompt:focus-within, .prompt:active { border-color: var(--hx-accent); }
  .caret { display: inline-block; width: 2px; height: 14px; margin: 0 -1px; vertical-align: -2px; background: var(--hx-accent); }
  .runl { position: absolute; right: 6px; top: 7px; color: var(--hx-warn); font-size: 10px; }
  .keys { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .keys button { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 6px; font-size: 12px; display: grid; place-items: center; }
  /* anchored to the bottom: with the keyboard up the screen keeps its rows and the top is clipped */
  :global(.xterm) { position: absolute; left: 0; right: 0; bottom: 0; } :global(.xterm .xterm-viewport) { background: transparent !important; overflow-y: auto !important; }
  :global(.xterm .xterm-screen) { max-width: 100%; }
</style>
