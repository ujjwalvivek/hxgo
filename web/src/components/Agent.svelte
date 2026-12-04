<script>
  // Agent tab: the real opencode TUI, in its own persistent pty on the server (id "agent",
  // started in the projects root). Same xterm machinery as Term, always the raw screen.
  // Phone extras: a key row for what the iOS keyboard lacks, A−/A+ to fit the TUI,
  // and swipes on the screen turn into mouse-wheel scrolls (opencode turns on mouse reporting).
  import { agentTerm as t } from '../lib/term.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { focusKeyboard, keep } from '../lib/keyboard.js'
  import { I } from '../lib/icons.js'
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
  function ts(e) { y0 = e.touches[0].clientY; acc = 0; moved = false }
  function tm(e) {
    if (y0 == null) return
    const y = e.touches[0].clientY, step = t.fontSize * 1.4
    acc += y - y0; y0 = y
    const n = Math.trunc(acc / step)
    if (n) { moved = true; acc -= n * step; wheel(n > 0, Math.abs(n)) }
    e.preventDefault()
  }
  function te() { y0 = null; if (!moved) tapType() }

  const keys = [
    ['Esc', () => t.sink.key('Escape')], ['Ctrl', () => (t.ctrl = !t.ctrl)], ['Tab', () => t.sink.key('Tab')],
    ['↑', () => t.sink.key('Up')], ['↓', () => t.sink.key('Down')], ['←', () => t.sink.key('Left')], ['→', () => t.sink.key('Right')],
    ['⏎', () => t.sink.key('Enter')], ['nl', () => t.send('\n')], ['/', () => t.send('/')], ['@', () => t.send('@')], ['!', () => t.send('!')],
    ['^X', () => t.send('\x18')], ['^P', () => t.send('\x10')], ['^C', () => t.send('\x03')], ['PgUp', () => t.send('\x1b[5~')], ['PgDn', () => t.send('\x1b[6~')],
  ]
</script>

<div class="agent" data-testid="panel-agent" class:shown aria-hidden={!shown}>
  <div class="head">
    <span class="ttl ell"><span class="ic acc">{I.agent}</span>opencode <span class="dim">· .devlogs{size ? ` · ${size}` : ''}</span>{#if t.conn !== 'open'} <span class="warn">· {t.conn === 'connecting' ? 'starting…' : 'offline'}</span>{/if}</span>
    <button class="hb" data-testid="agent-zoom-out" onclick={() => t.zoom(-1)} aria-label="Smaller text">A−</button>
    <button class="hb" data-testid="agent-zoom-in" onclick={() => t.zoom(1)} aria-label="Bigger text">A+</button>
    <button class="hb" data-testid="agent-restart" onclick={() => t.restart()} aria-label="Restart opencode">↻</button>
    <button data-testid="agent-close" class="hb back" onclick={() => app.close()}>‹ Editor</button>
  </div>
  <div class="body" ontouchstart={ts} ontouchmove={tm} ontouchend={te}>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="xt" data-testid="agent-screen" bind:this={xel} onclick={tapType}></div>
  </div>
  <div class="keys">{#each keys as [l, f]}<button class="key" class:on={l === 'Ctrl' && t.ctrl} class:hot={l === '⏎'} onpointerdown={keep} onclick={f}>{l}</button>{/each}</div>
</div>

<style>
  .agent { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-night); color: var(--hx-fg);
    transform: translateY(100%); visibility: hidden; transition: transform .2s ease-out, visibility 0s .2s; font-size: 11px; }
  .agent.shown { transform: none; visibility: visible; transition: transform .2s ease-out; }
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: center; border-bottom: 1px solid var(--hx-border); background: linear-gradient(180deg, #2A0E1A, var(--hx-night)); }
  .ttl { flex: 1; min-width: 0; padding-left: 6px; color: var(--hx-fg); font-weight: 600; }
  .ttl .dim { font-weight: 400; }
  .warn { color: var(--hx-warn); font-weight: 400; }
  .hb { height: 26px; padding: 0 7px; color: var(--hx-muted); flex-shrink: 0; }
  .back { color: var(--hx-accent); font-weight: 600; font-size: 12px; }
  .body { flex: 1; min-height: 0; position: relative; overflow: hidden; touch-action: none; }
  .xt { position: absolute; inset: 2px 3px; overflow: hidden; cursor: pointer; }
  .keys { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; background: var(--hx-bg); border-top: 1px solid var(--hx-border); }
  .keys button { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 6px; font-size: 12px; }
  .keys button.on { background: linear-gradient(180deg, #964A65, #843D57); border-color: var(--hx-accent); }
</style>
