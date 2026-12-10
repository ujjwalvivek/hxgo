<script>
  // Agent tab: the real opencode TUI, in its own persistent pty on the server (id "agent",
  // started in the projects root). Same xterm machinery as Term, always the raw screen.
  // Phone extras: typing goes through an invisible field laid over opencode's cursor. It keeps
  // what was typed (so iOS can autocorrect, predict and offer Paste on a long-press there) and
  // every edit is mirrored into opencode as it happens. Taps elsewhere on the screen click inside
  // opencode; swipes scroll (mouse wheel); "sel" turns swipes into a selection for "copy".
  import { agentTerm as t, agentLabel } from '../lib/term.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { api, upload } from '../lib/api.js'
  import { pasteImage } from '../lib/clip.js'
  import { ui } from '../lib/ui.svelte.js'
  import { keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { shown } = $props()

  let xel = $state(), inp = $state()
  $effect(() => { if (xel) return t.mount(xel) })
  $effect(() => { if (shown) { t.start(); t.refit() } else inp?.blur() })
  // the panel turns visible in the same moment it is asked to focus; if the browser still saw it
  // hidden and refused, try once more on the next frame (the first, in-gesture try raises iOS's keyboard)
  const focusField = () => { inp?.focus({ preventScroll: true }); if (inp && document.activeElement !== inp) requestAnimationFrame(() => inp?.focus({ preventScroll: true })) }
  $effect(() => { t.focusInput = focusField; return () => (t.focusInput = null) })

  const size = $derived.by(() => { t.tick; t.fontSize; return t.term ? `${t.term.cols}×${t.term.rows}` : '' })
  // the field sits on opencode's cursor cell and runs to the right edge, one row high
  let body = $state()
  const spot = $derived.by(() => {
    t.tick; t.fontSize
    const x = t.term, sc = x?.element?.querySelector('.xterm-screen')
    if (!x || !sc || !body) return ''
    const r = sc.getBoundingClientRect(), b = body.getBoundingClientRect()
    const w = r.width / x.cols, h = r.height / x.rows, cur = x.buffer.active
    const left = r.left - b.left + cur.cursorX * w, top = r.top - b.top + cur.cursorY * h
    return `left:${left}px;top:${top}px;width:${Math.max(w * 4, b.width - left)}px;height:${h}px`
  })
  const tracking = () => t.term && t.term.modes.mouseTrackingMode !== 'none'

  // ---- the invisible field: what it holds was typed into opencode's prompt since the last Enter.
  // Each edit is sent as backspaces back to where the text changed, then the new tail, so
  // autocorrect, predictions, dictation and the native Paste all land in opencode too.
  let last = ''
  const QUOTES = { '\u2018': "'", '\u2019': "'", '\u201C': '"', '\u201D': '"' }
  const plain = (s) => s.replace(/[\u2018\u2019\u201C\u201D]/g, (c) => QUOTES[c])
  function sync() {
    const v = inp.value
    if (t.ctrl && v.length === last.length + 1 && v.startsWith(last)) {
      t.ctrl = false; t.send(String.fromCharCode(v.slice(-1).toUpperCase().charCodeAt(0) & 31)); inp.value = last; return
    }
    let p = 0
    const n = Math.min(v.length, last.length)
    while (p < n && v[p] === last[p]) p++
    if (p > 0 && /[\uD800-\uDBFF]/.test(v[p - 1])) p--   // never split a surrogate pair
    const del = [...last.slice(p)].length, add = plain(v.slice(p))
    const bs = '\x7f'.repeat(del)
    if (/[\r\n]/.test(add)) { if (bs) t.send(bs); t.term?.paste(add) }   // multi-line: one bracketed paste, so it isn't sent line by line
    else if (bs || add) t.send(bs + add)
    last = v
  }
  const clearField = () => { if (inp) inp.value = ''; last = '' }
  // the caret always sits at the end of the field, where opencode's cursor is: a tap or a
  // long-press inside the field must not move it (edits are mirrored as "back up, retype the tail")
  const toEnd = () => { if (inp && document.activeElement === inp) { const n = inp.value.length; if (inp.selectionStart !== n || inp.selectionEnd !== n) inp.setSelectionRange(n, n) } }
  let composing = false
  $effect(() => {
    const f = () => { if (!composing) toEnd() }
    document.addEventListener('selectionchange', f)
    return () => document.removeEventListener('selectionchange', f)
  })
  function submit() { t.send('\r'); clearField() }
  function onKey(e) {
    if (e.isComposing) return
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); submit() }
    else if (e.key === 'Backspace' && !inp.value) { e.preventDefault(); t.send('\x7f') }
    else if (!inp.value && ['ArrowUp', 'ArrowDown', 'Escape', 'Tab'].includes(e.key)) { e.preventDefault(); raw({ ArrowUp: '\x1b[A', ArrowDown: '\x1b[B', Escape: '\x1b', Tab: '\t' }[e.key]) }
  }
  // a raw key that can change opencode's prompt on its own (history, cancel): start the field over
  function raw(seq) { t.send(seq); clearField() }

  // ---- the screen: taps click, swipes scroll, or select in sel mode
  let sel = $state(false), selFrom = 0
  function cell(x, y) {
    const sc = t.term?.element?.querySelector('.xterm-screen')
    if (!sc) return null
    const r = sc.getBoundingClientRect(), cols = t.term.cols, rows = t.term.rows
    return { col: Math.min(cols, Math.max(1, Math.floor(((x - r.left) / r.width) * cols) + 1)), row: Math.min(rows, Math.max(1, Math.floor(((y - r.top) / r.height) * rows) + 1)) }
  }
  const mouse = (b, c, up = false) => t.send(`\x1b[<${b};${c.col};${c.row}${up ? 'm' : 'M'}`)
  function wheel(up, n) {
    const x = t.term
    if (tracking()) {
      const col = Math.max(1, Math.floor(x.cols / 2)), row = Math.max(1, Math.floor(x.rows / 2))
      t.send(`\x1b[<${up ? 64 : 65};${col};${row}M`.repeat(n))
    } else t.send((up ? '\x1b[A' : '\x1b[B').repeat(n))
  }
  function select(a, b) {
    const x = t.term, cols = x.cols, top = x.buffer.active.viewportY
    let s = (a.row - 1) * cols + a.col - 1, e = (b.row - 1) * cols + b.col - 1
    if (s > e) [s, e] = [e, s]
    x.select(s % cols, top + Math.floor(s / cols), e - s + 1)
  }
  // the screen itself takes no pointer events (xterm would grab focus); taps and swipes land here
  let y0 = null, acc = 0, moved = false, start = null, at = null, rd = 0
  const onField = (e) => e.target === inp
  function ts(e) {
    if (onField(e)) { y0 = null; return }   // the field's own touch: focus, long-press Paste
    const p = e.touches[0]
    y0 = p.clientY; acc = 0; moved = false; clearTimeout(rd)
    start = { x: p.clientX, y: p.clientY, c: cell(p.clientX, p.clientY) }; at = start.c
  }
  function tm(e) {
    if (y0 == null) return
    const p = e.touches[0]
    if (sel) {
      if (!moved && Math.hypot(p.clientX - start.x, p.clientY - start.y) < 6) return
      const c = cell(p.clientX, p.clientY)
      if (!c || !start.c) return
      if (!moved) { moved = true; selFrom = performance.now(); if (tracking()) mouse(0, start.c) }
      if (tracking() && (c.col !== at.col || c.row !== at.row)) mouse(32, c)
      at = c; select(start.c, c)
      return
    }
    const y = p.clientY, step = t.fontSize * 1.4
    acc += y - y0; y0 = y
    const n = Math.trunc(acc / step)
    if (n) { moved = true; acc -= n * step; wheel(n > 0, Math.abs(n)) }
  }
  function te(e) {
    if (onField(e) || y0 == null) { y0 = null; return }
    y0 = null
    e.preventDefault()   // no second, synthetic click
    if (sel) { if (moved && tracking()) mouse(0, at, true); return }
    if (!moved) {
      // a tap clicks where it lands (tabs, buttons, list items); without mouse reporting it opens the prompt
      // (a click can move opencode's cursor, so the field starts over)
      if (tracking() && start.c) { mouse(0, start.c); mouse(0, start.c, true); clearField() } else t.focusInput?.()
      return
    }
    // a scroll can leave stale cells behind (partial repaints over a grid that drifted): once the
    // swipe settles, repaint the whole screen
    clearTimeout(rd); rd = setTimeout(() => t.redraw(), 450)
  }
  // the sessions list, like the terminal's shell list: switch, start another, close this one
  let menu = $state(false)
  // the session's own name (the title claude or opencode set), refreshed now and then
  const curName = $derived(t.agents.find((a) => a.id === t.id)?.name || '')
  $effect(() => { if (!shown) return; t.loadAgents(); const iv = setInterval(() => t.loadAgents(), 10_000); return () => clearInterval(iv) })
  function openMenu() { menu = !menu; if (menu) t.loadAgents() }
  function pick(id, kind) { ui.agent = kind; ui.agentId = id; ui.agentLast = { ...ui.agentLast, [kind]: id }; menu = false }
  // the quick switch: the other agent, at the session of it you looked at last
  function toKind(kind) {
    if (kind === t.agentKind) return openMenu()
    const last = ui.agentLast[kind]
    const alive = last && t.agents.some((a) => a.id === last && a.alive !== false)
    pick(alive ? last : t.agents.find((a) => a.kind === kind && a.alive !== false)?.id || '', kind)
  }
  function newSession(kind) { pick(t.newAgentId(kind), kind) }
  async function closeSession() {
    menu = false
    const id = t.id
    try { await api('/api/shells/kill', { id }) } catch (e) { app.say(e.message, 'error') }
    await t.loadAgents()
    const next = t.agents.find((a) => a.id !== id && a.alive !== false)
    if (next) pick(next.id, next.kind); else t.connect()   // the last one: start it fresh
  }
  function copy() { if (t.copySelection(selFrom)) sel = false }
  // images for the agent: uploaded to the server, then their paths pasted into the prompt, the way
  // a drag-and-drop does on a desktop; claude and opencode attach an image path pasted like that
  async function sendImages(files) {
    const paths = []
    for (const f of files) {
      try { paths.push((await upload(f)).path) } catch (e) { app.say(`image: ${e.message}`, 'error') }
    }
    if (!paths.length) return
    t.focusInput?.()
    t.term?.paste(paths.join(' '))
    app.say(paths.length === 1 ? 'image attached' : `${paths.length} images attached`)
  }
  let picker = $state()
  async function paste() {
    // an image on the clipboard goes in as an image; anything else as text
    const img = await pasteImage()
    if (img) return sendImages([img])
    t.focusInput?.(); t.pasteClipboard()
  }

  const keys = [
    ['esc', () => raw('\x1b')], ['ctrl', () => (t.ctrl = !t.ctrl)], ['@tab', () => t.send('\t')],
    ['@up', () => raw('\x1b[A')], ['@down', () => raw('\x1b[B')], ['@left', () => t.send('\x1b[D')], ['@right', () => t.send('\x1b[C')], ['@ret', submit], ['clr', () => raw('\x05\x15')], ['home', () => raw('\x01')], ['end', () => raw('\x05')],
    ['sel', () => { sel = !sel; if (!sel) t.term?.clearSelection() }], ['copy', copy], ['paste', paste], ['img', () => picker?.click()],
    ['nl', () => t.send('\n')], ['/', () => t.send('/')], ['@', () => t.send('@')], ['!', () => t.send('!')],
    ['C-x', () => t.send('\x18')], ['C-p', () => t.send('\x10')], ['C-c', () => raw('\x03')], ['pgup', () => t.send('\x1b[5~')], ['pgdn', () => t.send('\x1b[6~')],
  ]
</script>

<input bind:this={picker} type="file" accept="image/*" multiple hidden data-testid="agent-image-input" onchange={(e) => { const fs = [...e.currentTarget.files]; e.currentTarget.value = ''; sendImages(fs) }}>
<div class="agent" data-testid="panel-agent" class:shown aria-hidden={!shown}>
  <div class="head">
    <span class="ttl"><Icon n="agent" class="acc" /><span class="kinds" role="group" aria-label="Agent">{#each ['claude', 'opencode'] as k}<button class="kd" class:off={t.agentKind !== k} data-testid="agent-kind-{k}" onclick={() => toKind(k)}>{k}</button>{/each}</span><button class="who ell" data-testid="agent-switch" onclick={openMenu} aria-label="Agent sessions"><span class="ell">{curName || agentLabel(t.id, t.agentKind)}</span><Icon n={menu ? 'chevDown' : 'chev'} class="chev" /></button>{#if size}<button class="sz" data-testid="agent-redraw" onclick={() => t.redraw()} aria-label="Redraw the screen">{size}</button>{/if}{#if t.conn !== 'open'}<span class="warn">{t.conn === 'connecting' ? 'starting…' : 'offline'}</span>{/if}</span>
    <button class="hb" data-testid="agent-zoom-out" onclick={() => t.zoom(-1)} aria-label="Smaller text">A-</button>
    <button class="hb" data-testid="agent-zoom-in" onclick={() => t.zoom(1)} aria-label="Bigger text">A+</button>
    <button class="hb" data-testid="agent-restart" onclick={() => t.restart()} aria-label="Restart the agent"><Icon n="refresh" /></button>
    <button data-testid="agent-close" class="hb back" onclick={() => app.close()}><Icon n="left" />editor</button>
  </div>
  {#if menu}
    <div class="amenu" data-testid="agent-menu">
      {#each t.agents as a}
        <button class:on={a.id === t.id} data-testid="agent-session" data-id={a.id} onclick={() => pick(a.id, a.kind)}><span class="row ell"><span class="kd">{a.kind}</span><span class="ell">{a.name || agentLabel(a.id, a.kind)}</span></span>{#if a.alive === false}<span class="dim">exited</span>{/if}</button>
      {:else}<div class="dim mnote">no sessions yet</div>{/each}
      <div class="mrow"><button data-testid="agent-new-claude" onclick={() => newSession('claude')}><Icon n="plus" />claude</button><button data-testid="agent-new-opencode" onclick={() => newSession('opencode')}><Icon n="plus" />opencode</button><button class="kill" data-testid="agent-close-session" onclick={closeSession}>close this</button></div>
    </div>
  {/if}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="body" class:sel bind:this={body} data-testid="agent-tap" ontouchstart={ts} ontouchmove={tm} ontouchend={te} onclick={(e) => !onField(e) && t.focusInput?.()}>
    <div class="xt" data-testid="agent-screen" bind:this={xel}></div>
    <textarea bind:this={inp} class="ghost" style={spot} data-testid="agent-input" rows="1" aria-label="type into opencode" autocapitalize="sentences" autocorrect="on" spellcheck="true" enterkeyhint="send"
      oninput={sync} onkeydown={onKey} onfocus={() => setTimeout(toEnd)} oncompositionstart={() => (composing = true)} oncompositionend={() => { composing = false; toEnd() }}></textarea>
  </div>
  <div class="keys">{#each keys as [l, f]}<button class="key" data-testid="agent-key-{l}" class:on={(l === 'ctrl' && t.ctrl) || (l === 'sel' && sel)} class:hot={l === '@ret' || (l === 'copy' && sel)} onpointerdown={keep} onclick={f}>{#if l[0] === '@' && l.length > 1}<Icon n={l.slice(1)} />{:else}{l}{/if}</button>{/each}</div>
</div>

<style>
  .agent { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-night); color: var(--hx-fg);
    transform: translateY(100%); visibility: hidden; transition: transform .18s ease-out, visibility 0s .18s; font-size: 11px; }
  .agent.shown { transform: none; visibility: visible; transition: transform .18s ease-out; }
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: stretch; border-bottom: 1px solid var(--hx-border); border-top: 1px solid var(--hx-accent); }
  .ttl { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; padding: 0 8px; font-weight: 600; }
  .ttl :global(.acc) { color: var(--hx-accent); }
  .amenu { flex-shrink: 0; display: flex; flex-direction: column; background: var(--hx-bg); border-bottom: 1px solid var(--hx-border); }
  .amenu > button { height: var(--row-h); padding: 0 10px; text-align: left; display: flex; align-items: center; justify-content: space-between; gap: 8px; border-left: 2px solid transparent; }
  .amenu > button.on { font-weight: 600; background: var(--hx-panel); border-left-color: var(--hx-accent); }
  .mnote { padding: 4px 10px; font-size: 11px; }
  .mrow { display: flex; border-top: 1px solid var(--hx-border); } .mrow button { flex: 1; height: var(--row-h); display: flex; align-items: center; justify-content: center; gap: 4px; color: var(--hx-accent); } .mrow .kill { color: var(--hx-err); border-left: 1px solid var(--hx-border); }
  .kinds { display: inline-flex; gap: 1px; flex-shrink: 0; margin-right: 6px; }
  .kinds .kd { margin-right: 0; height: 18px; display: inline-flex; align-items: center; }
  .kd.off { background: var(--hx-surface); color: var(--hx-muted); }
  .kd { font-size: 9px; font-weight: 600; text-transform: uppercase; letter-spacing: .04em; color: var(--ink); background: var(--hx-accent); padding: 0 4px; margin-right: 6px; flex-shrink: 0; }
  .who { display: flex; align-items: center; min-width: 0; }
  .row { display: flex; align-items: center; min-width: 0; }
  .who :global(.chev) { width: 10px; height: 10px; color: var(--hx-dim); margin-left: 4px; }
  .who { font: inherit; font-weight: 600; min-width: 0; text-align: left; } .who .dim { font-weight: 400; }
  .ttl .dim { font-weight: 400; } .sz { font-size: 10px; color: var(--hx-dim); font-weight: 400; }
  .warn { color: var(--hx-warn); font-weight: 400; }
  .hb { display: flex; align-items: center; gap: 4px; padding: 0 9px; color: var(--hx-muted); border-left: 1px solid var(--hx-border); flex-shrink: 0; }
  .back { color: var(--ink); background: var(--hx-accent); font-weight: 600; font-size: 12px; border-left: 0; }
  .body { flex: 1; min-height: 0; position: relative; overflow: hidden; touch-action: none; }
  .body { cursor: pointer; }
  .xt { position: absolute; inset: 2px 3px; overflow: hidden; pointer-events: none; }
  .body.sel { outline: 1px solid var(--hx-accent); outline-offset: -1px; }
  /* invisible: text, caret and selection all transparent; 16px so iOS doesn't zoom on focus */
  .ghost { position: absolute; z-index: 2; margin: 0; padding: 0; border: 0; outline: none; resize: none; overflow: hidden; white-space: nowrap;
    font-size: 16px; line-height: 1; background: transparent; color: transparent; caret-color: transparent; -webkit-text-fill-color: transparent; }
  .ghost::selection { background: transparent; }
  .keys { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; overflow-x: auto; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .keys button { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 6px; font-size: 12px; display: grid; place-items: center; }
</style>
