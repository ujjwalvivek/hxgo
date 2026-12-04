<script>
  // Draws the server's viewport frame as plain DOM. No contenteditable: taps become
  // {t:'tap'} and typing goes through the hidden textarea.
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'

  let { onTap } = $props()
  const LH = 18
  let box = $state(), probe = $state()
  const v = $derived(editor.view)
  const insert = $derived(v?.mode === 'insert')

  function segs(line, v) {
    const t = line.text, len = t.length, n = line.n
    const sels = (v.sels || []).filter((s) => s.l === n)
    const curs = (v.cursors || []).filter((c) => c.l === n)
    const hl = line.hl || []
    const cuts = new Set([0, len])
    for (const [a, b] of hl) { cuts.add(Math.min(a, len)); cuts.add(Math.min(b, len)) }
    for (const s of sels) { cuts.add(Math.min(s.from, len)); cuts.add(Math.min(s.to, len)) }
    for (const c of curs) if (c.c < len) { cuts.add(c.c); cuts.add(c.c + (/[\uD800-\uDBFF]/.test(t[c.c]) ? 2 : 1)) }
    const dg = (v.diags || []).filter((d) => d.l === n)
    for (const d of dg) { cuts.add(Math.min(d.from, len)); cuts.add(Math.min(Math.max(d.to, d.from + 1), len)) }
    const xs = [...cuts].filter((x) => x >= 0 && x <= len).sort((a, b) => a - b)
    const out = []
    for (let i = 0; i < xs.length - 1; i++) {
      const a = xs[i], b = xs[i + 1]
      if (b <= a) continue
      const h = hl.find(([x, y]) => x <= a && a < y)
      const cur = curs.find((c) => c.c === a)
      const d = dg.find((x) => x.from <= a && a < Math.max(x.to, x.from + 1))
      out.push({ a, s: t.slice(a, b), k: (h ? 's-' + h[2] : '') + (d ? ' sq sq-' + d.sev : ''), sel: sels.some((s) => s.from <= a && a < s.to), cur: !!cur, pri: !!cur?.primary })
    }
    // the end-of-line cell: cursor past the last char, or a selection covering the newline
    const ec = curs.find((c) => c.c >= len)
    const es = sels.some((s) => s.to > len)
    if (ec || es) out.push({ a: len, s: '', k: 'eol', sel: es, cur: !!ec, pri: !!ec?.primary })
    return out
  }

  const curLine = $derived(v?.cursors?.find((c) => c.primary)?.l ?? v?.cursors?.[0]?.l)
  const diagsAt = (n) => (v?.diags || []).filter((d) => d.l === n && n === curLine)
  const digits = $derived(Math.max(2, String((v?.doc?.lines ?? 0) || 1).length))

  // --- keep the server's rows/cols in step with the box (keyboard, rotation)
  $effect(() => {
    if (!box || !probe) return
    const ro = new ResizeObserver(() => measure())
    ro.observe(box)
    measure()
    return () => ro.disconnect()
  })
  function measure() {
    if (!box || !probe) return
    const cw = probe.getBoundingClientRect().width / 10 || 7.2
    const gutter = 3 + 10 + (digits + 1) * cw + 6
    editor.resize(Math.max(3, Math.floor((box.clientHeight - 4) / LH)), Math.max(10, Math.floor((box.clientWidth - gutter - 4) / cw)))
  }

  // --- wrapping can push the cursor below the fold: ask the server to scroll down
  let scrolledFor = null
  let heldAt = null
  const curKey = (f) => { const c = f?.cursors?.find((c) => c.primary) ?? f?.cursors?.[0]; return c ? `${f.doc?.path}:${c.l}:${c.c}` : 'none' }
  $effect(() => {
    const f = v
    if (!f || !box || scrolledFor === f) return
    if (heldAt && heldAt === curKey(f)) return   // the user scrolled away from the cursor on purpose
    heldAt = null
    queueMicrotask(() => {
      const el = box.querySelector('.pri') || box.querySelector('.cur')
      if (!el) return
      const H = box.clientHeight, top = box.getBoundingClientRect().top
      const bottom = el.getBoundingClientRect().bottom - top
      if (bottom <= H) return
      let need = bottom - H, k = 0
      for (const r of box.querySelectorAll('.row')) { if (need <= 0) break; need -= r.getBoundingClientRect().height; k++ }
      scrolledFor = f
      editor.scroll((f.top ?? 0) + Math.max(1, k))
    })
  })

  // Taps are handled on touchend, not click: WebKit moves a click to the nearest button within a
  // finger's reach, so a tap on the first line used to open the top bar's Files/Git panel.
  let t0 = null
  function touchStart(e) {
    const t = e.touches[0]
    t0 = e.touches.length === 1 ? { x: t.clientX, y: t.clientY, at: Date.now() } : null
    fling = 0; drag = null
  }
  function touchEnd(e) {
    const t = e.changedTouches[0], s = t0; t0 = null
    if (drag) { endDrag(); return }
    if (!s || !t || Math.hypot(t.clientX - s.x, t.clientY - s.y) > 10 || Date.now() - s.at > 600) return
    e.preventDefault() // no click after this touch, so nothing else gets it
    tapAt(document.elementFromPoint(t.clientX, t.clientY), t.clientX, t.clientY)
    onTap?.()
  }
  function tap(e) { tapAt(e.target, e.clientX, e.clientY) }

  // --- vertical drag scrolls the view (the server keeps that top until the cursor moves),
  // with a short fling after a quick release. Horizontal swipes stay with the buffer switcher.
  let drag = null, fling = 0, sent = -1, raf = 0
  function want(top) {
    heldAt = curKey(v)
    const max = Math.max(0, (v?.doc?.lines ?? 1) - 1)
    top = Math.max(0, Math.min(max, Math.round(top)))
    if (top === sent) return
    sent = top
    if (!raf) raf = requestAnimationFrame(() => { raf = 0; editor.scroll(sent) })
  }
  function touchMove(e) {
    const t = e.touches[0], s = t0
    if (!t || e.touches.length !== 1) return
    if (!drag) {
      if (!s) return
      const dx = t.clientX - s.x, dy = t.clientY - s.y
      if (Math.abs(dy) < 10 || Math.abs(dy) < Math.abs(dx)) return
      drag = { y: t.clientY, top: v?.top ?? 0, samples: [] }
      sent = drag.top
    }
    e.preventDefault()
    const now = performance.now()
    drag.samples.push([now, t.clientY]); if (drag.samples.length > 6) drag.samples.shift()
    want(drag.top - (t.clientY - drag.y) / LH)
  }
  function endDrag() {
    const d = drag; drag = null
    const sm = d.samples, a = sm[0], b = sm.at(-1)
    if (!a || b[0] - a[0] < 10 || performance.now() - b[0] > 80) return
    let vel = -(b[1] - a[1]) / (b[0] - a[0]) / LH   // lines per ms
    if (Math.abs(vel) < 0.02) return
    let top = sent, last = performance.now()
    const id = ++fling
    const step = (now) => {
      if (fling !== id) return
      const dt = now - last; last = now
      top += vel * dt; vel *= Math.pow(0.996, dt)
      want(top)
      if (Math.abs(vel) > 0.004) requestAnimationFrame(step)
    }
    requestAnimationFrame(step)
  }
  $effect(() => {
    if (!box) return
    box.addEventListener('touchmove', touchMove, { passive: false })
    return () => box.removeEventListener('touchmove', touchMove)
  })
  function tapAt(target, x, y) {
    const row = target?.closest?.('.row')
    if (!row || !v || !box.contains(row)) return
    const n = +row.dataset.n
    let col = 0
    if (target.closest('.txt')) {
      const r = document.caretRangeFromPoint?.(x, y)
      const p = !r && document.caretPositionFromPoint?.(x, y)
      const node = r ? r.startContainer : p?.offsetNode
      const off = r ? r.startOffset : p?.offset ?? 0
      let o = off
      // caret APIs snap to the nearest gap; a tap on a char's right half means that char, not the next
      if (node?.nodeType === 3 && o > 0) {
        const rg = document.createRange(); rg.setStart(node, o - 1); rg.setEnd(node, o)
        const b = rg.getBoundingClientRect()
        if (x >= b.left && x < b.right && y >= b.top && y < b.bottom) o -= 1
      }
      const span = (node?.nodeType === 3 ? node.parentElement : node)?.closest?.('[data-c]')
      if (span && row.contains(span)) col = span.classList.contains('eol') ? +span.dataset.c : +span.dataset.c + o
      else col = (v.lines.find((l) => l.n === n)?.text.length) ?? 0
      // right of the last character on the line's last visual row: end of line
      const txt = row.querySelector('.txt'), last = txt?.lastElementChild
      if (last) {
        const lb = last.getBoundingClientRect()
        if (y >= lb.top && x >= lb.right) col = (v.lines.find((l) => l.n === n)?.text.length) ?? col
      }
    }
    editor.tap(n, col)
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="code" data-testid="editor" bind:this={box} onclick={tap} ontouchstart={touchStart} ontouchend={touchEnd} onmousedown={(e) => insert && e.preventDefault()} class:ins={insert}>
  <span class="probe" bind:this={probe} aria-hidden="true">MMMMMMMMMM</span>
  {#if v && (v.lines?.length > 1 || v.lines?.[0]?.text || v.doc?.path)}
    {#each v.lines as line (line.n)}
      <div class="row" data-testid="line" class:cl={line.n === curLine} data-n={line.n}>
        <span class="gut" style="width:calc({digits + 1}ch + 19px)"><span class="bar {line.diff || ''}" data-testid="gutter-diff" data-kind={line.diff || ''}></span><span class="dg {line.diag || ''}">{#if line.diag}<i class="dm"></i>{/if}</span><span class="num">{line.n + 1}</span></span>
        <span class="txt" data-testid="line-text">{#each segs(line, v) as s}<span data-c={s.a} data-testid={s.cur && s.pri ? 'cursor' : s.sel ? 'sel' : undefined} class="{s.k}" class:sel={s.sel} class:cur={s.cur} class:pri={s.pri}>{s.s}</span>{/each}</span>
      </div>
      {#each diagsAt(line.n) as d}
        <div class="diag {d.sev}" style="margin-left:calc({digits + 1}ch + 19px)"><b>{d.sev}</b> {d.msg}</div>
      {/each}
    {/each}
  {:else}
    <div class="row cl"><span class="gut" style="width:calc({digits + 1}ch + 19px)"><span class="bar"></span><span class="dg"></span><span class="num">1</span></span><span class="txt"><span class="cur pri eol" data-c="0"></span></span></div>
  {/if}
</div>

<style>
  .code { flex: 1; min-height: 0; overflow: hidden; position: relative; cursor: pointer; /* iOS only sends click to elements that look clickable */ padding: 2px 0; font-size: 12px; line-height: 18px; background: var(--hx-bg); }
  .probe { position: absolute; visibility: hidden; white-space: pre; font-size: 12px; }
  .row { display: flex; align-items: flex-start; }
  .row.cl { background: var(--hx-surface); }
  .gut { flex-shrink: 0; display: flex; height: 18px; color: var(--hx-dim); }
  .bar { width: 3px; height: 18px; margin-right: 0; }
  .bar.add { background: var(--hx-add); } .bar.mod { background: var(--hx-accent); } .bar.del { border-top: 3px solid var(--hx-err); }
  .dg { width: 10px; display: grid; place-items: center; } .dm { display: block; width: 5px; height: 5px; background: currentColor; } .dg.warning { color: var(--hx-warn); } .dg.error { color: var(--hx-err); } .dg.error .dm { width: 6px; height: 6px; } .dg.info, .dg.hint { color: var(--hx-muted); }
  .num { flex: 1; text-align: right; padding-right: 6px; }
  .cl .num { color: var(--hx-accent); font-weight: 600; }
  .txt { flex: 1; min-width: 0; white-space: pre-wrap; word-break: break-all; overflow-wrap: anywhere; tab-size: 4; padding-right: 4px; }
  .sel { background: var(--hx-plum); }
  .cur { background: var(--hx-accent); color: var(--hx-bg) !important; }
  .cur:not(.pri) { background: var(--hx-rose); }
  .ins .cur { background: transparent; color: inherit !important; position: relative; }
  .ins .cur.sel { background: var(--hx-plum); }
  .ins .cur::before { content: ''; position: absolute; left: 0; top: 0; bottom: 0; width: 2px; background: var(--hx-accent); }
  .eol { display: inline-block; width: 1ch; height: 18px; vertical-align: top; }
  .diag b { font-weight: 600; text-transform: uppercase; font-size: 9px; letter-spacing: .06em; }
  .diag { border-left: 2px solid currentColor; margin-top: 1px; margin-bottom: 2px; padding: 0 4px 0 6px; font-size: 10px; line-height: 15px; color: var(--hx-warn); white-space: pre-wrap; overflow-wrap: anywhere; }
  .diag.error { color: var(--hx-err); }
  .hint { color: var(--hx-dim); }
  .s-keyword { color: var(--s-keyword); } .s-string { color: var(--s-string); } .s-comment { color: var(--s-comment); font-style: italic; }
  .s-function { color: var(--s-function); } .s-type { color: var(--s-type); } .s-number { color: var(--s-number); } .s-constant { color: var(--s-constant); }
  .s-builtin { color: var(--s-builtin); } .s-variable { color: var(--s-variable); } .s-property { color: var(--s-property); } .s-punctuation { color: var(--s-punctuation); }
  .s-operator { color: var(--s-operator); } .s-attribute { color: var(--s-attribute); } .s-tag { color: var(--s-tag); } .s-macro { color: var(--s-macro); }
  .s-namespace { color: var(--s-namespace); } .s-label { color: var(--s-label); } .s-escape { color: var(--s-escape); } .s-special { color: var(--s-special); }
  .s-error { color: var(--s-error); text-decoration: underline wavy; }
  /* language-server squiggles, coloured by severity */
  .sq { text-decoration: underline wavy 1px; text-underline-offset: 3px; text-decoration-skip-ink: none; }
  .sq-error { text-decoration-color: var(--hx-err); } .sq-warning { text-decoration-color: var(--hx-warn); }
  .sq-info, .sq-hint { text-decoration-color: var(--hx-muted); text-decoration-style: dotted; }
</style>
