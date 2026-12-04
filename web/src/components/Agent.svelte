<script>
  // Agent tab: the real opencode TUI, in its own persistent pty on the server (id "agent",
  // started in the projects root). Same xterm machinery as Term, always the raw screen.
  // Phone extras: a key row for what the iOS keyboard lacks, A−/A+ to fit the TUI,
  // and swipes on the screen turn into mouse-wheel scrolls (opencode turns on mouse reporting).
  import { agentTerm as t } from '../lib/term.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { focusKeyboard, keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { shown } = $props()

  let xel = $state()
  $effect(() => { if (xel) return t.mount(xel) })
  $effect(() => { if (shown) { t.start(); t.refit() } })

  const tapType = () => focusKeyboard(t.sink)
  const size = $derived.by(() => { t.tick; t.fontSize; return t.term ? `${t.term.cols}×${t.term.rows}` : '' })

  // swipe → wheel. 1 notch per ~row height of travel.
  let y0 = null, acc = 0, moved = false
  function wheel(up, n) {
    const x = t.term, modes = x?.modes
    if (modes && modes.mouseTrackingMode !== 'none') {
      const col = Math.max(1, Math.floor(x.cols / 2)), row = Math.max(1, Math.floor(x.rows / 2))
      t.send(`\x1b[<${up ? 64 : 65};${col};${row}M`.repeat(n))
    } else t.send((up ? '\x1b[A' : '\x1b[B').repeat(n))
  }
  // the screen itself takes no pointer events (xterm would grab focus); taps and swipes land here
  function ts(e) { y0 = e.touches[0].clientY; acc = 0; moved = false; clearTimeout(rd) }
  function tm(e) {
    if (y0 == null) return
    const y = e.touches[0].clientY, step = t.fontSize * 1.4
    acc += y - y0; y0 = y
    const n = Math.trunc(acc / step)
    if (n) { moved = true; acc -= n * step; wheel(n > 0, Math.abs(n)) }
    e.preventDefault()
  }
  // a scroll can leave stale cells behind (partial repaints over a grid that drifted): once the
  // swipe settles, repaint the whole screen
  let rd = 0
  function te(e) {
    y0 = null
    if (!moved) { e.preventDefault(); tapType(); return }   // preventDefault: no second, synthetic click
    clearTimeout(rd); rd = setTimeout(() => t.redraw(), 450)
  }

  const keys = [
    ['esc', () => t.sink.key('Escape')], ['ctrl', () => (t.ctrl = !t.ctrl)], ['@tab', () => t.sink.key('Tab')],
    ['@up', () => t.sink.key('Up')], ['@down', () => t.sink.key('Down')], ['@left', () => t.sink.key('Left')], ['@right', () => t.sink.key('Right')],
    ['@ret', () => t.sink.key('Enter')], ['nl', () => t.send('\n')], ['/', () => t.send('/')], ['@', () => t.send('@')], ['!', () => t.send('!')],
    ['C-x', () => t.send('\x18')], ['C-p', () => t.send('\x10')], ['C-c', () => t.send('\x03')], ['pgup', () => t.send('\x1b[5~')], ['pgdn', () => t.send('\x1b[6~')],
  ]
</script>

<div class="agent" data-testid="panel-agent" class:shown aria-hidden={!shown}>
  <div class="head">
    <span class="ttl"><Icon n="agent" class="acc" /><span class="ell">opencode <span class="dim">.devlogs</span></span>{#if size}<button class="sz" data-testid="agent-redraw" onclick={() => t.redraw()} aria-label="Redraw the screen">{size}</button>{/if}{#if t.conn !== 'open'}<span class="warn">{t.conn === 'connecting' ? 'starting…' : 'offline'}</span>{/if}</span>
    <button class="hb" data-testid="agent-zoom-out" onclick={() => t.zoom(-1)} aria-label="Smaller text">A-</button>
    <button class="hb" data-testid="agent-zoom-in" onclick={() => t.zoom(1)} aria-label="Bigger text">A+</button>
    <button class="hb" data-testid="agent-restart" onclick={() => t.restart()} aria-label="Restart opencode"><Icon n="refresh" /></button>
    <button data-testid="agent-close" class="hb back" onclick={() => app.close()}><Icon n="left" />editor</button>
  </div>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="body" data-testid="agent-tap" ontouchstart={ts} ontouchmove={tm} ontouchend={te} onclick={tapType}>
    <div class="xt" data-testid="agent-screen" bind:this={xel}></div>
  </div>
  <div class="keys">{#each keys as [l, f]}<button class="key" class:on={l === 'ctrl' && t.ctrl} class:hot={l === '@ret'} onpointerdown={keep} onclick={f}>{#if l[0] === '@' && l.length > 1}<Icon n={l.slice(1)} />{:else}{l}{/if}</button>{/each}</div>
</div>

<style>
  .agent { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-night); color: var(--hx-fg);
    transform: translateY(100%); visibility: hidden; transition: transform .18s ease-out, visibility 0s .18s; font-size: 11px; }
  .agent.shown { transform: none; visibility: visible; transition: transform .18s ease-out; }
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: stretch; border-bottom: 1px solid var(--hx-border); border-top: 1px solid var(--hx-accent); }
  .ttl { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 0 8px; font-weight: 600; }
  .ttl :global(.acc) { color: var(--hx-accent); }
  .ttl .dim { font-weight: 400; } .sz { font-size: 10px; color: var(--hx-dim); font-weight: 400; }
  .warn { color: var(--hx-warn); font-weight: 400; }
  .hb { display: flex; align-items: center; gap: 4px; padding: 0 9px; color: var(--hx-muted); border-left: 1px solid var(--hx-border); flex-shrink: 0; }
  .back { color: var(--ink); background: var(--hx-accent); font-weight: 600; font-size: 12px; border-left: 0; }
  .body { flex: 1; min-height: 0; position: relative; overflow: hidden; touch-action: none; }
  .body { cursor: pointer; }
  .xt { position: absolute; inset: 2px 3px; overflow: hidden; pointer-events: none; }
  .keys { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .keys button { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 6px; font-size: 12px; display: grid; place-items: center; }
</style>
