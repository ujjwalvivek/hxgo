<script>
  // Full-screen image viewer: images from the tree, the switcher or a link open here instead of as
  // text. It opens fitted to the screen; pinch, pan and double-tap from there.
  import { apiBlob, qs } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'
  import Icon from './Icon.svelte'
  let url = $state(''), err = $state(''), size = $state(0), dims = $state('')
  // pinch to zoom (1–8×), drag to pan once zoomed, double-tap to zoom in or back to fit
  let scale = $state(1), tx = $state(0), ty = $state(0)
  let g = null, lastTap = 0
  const reset = () => { scale = 1; tx = 0; ty = 0 }
  const pts = (e) => [...e.touches].map((t) => [t.clientX, t.clientY])
  const dist = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1])
  const mid = (a, b) => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
  function ts(e) {
    const p = pts(e)
    if (p.length === 2) g = { pinch: true, d0: dist(p[0], p[1]), m0: mid(p[0], p[1]), s0: scale, x0: tx, y0: ty }
    else if (p.length === 1) g = { pinch: false, p0: p[0], x0: tx, y0: ty, moved: false }
  }
  function tm(e) {
    if (!g) return
    e.preventDefault()
    const p = pts(e)
    if (g.pinch && p.length === 2) {
      const s = Math.min(8, Math.max(1, (g.s0 * dist(p[0], p[1])) / g.d0))
      const m = mid(p[0], p[1])
      // keep the point under the fingers where it was
      tx = g.x0 + (m[0] - g.m0[0]); ty = g.y0 + (m[1] - g.m0[1]); scale = s
      if (s === 1) { tx = 0; ty = 0 }
    } else if (!g.pinch && p.length === 1) {
      const dx = p[0][0] - g.p0[0], dy = p[0][1] - g.p0[1]
      if (Math.abs(dx) + Math.abs(dy) > 6) g.moved = true
      if (scale > 1) { tx = g.x0 + dx; ty = g.y0 + dy }
      else if (dy > 0) ty = dy   // at fit size a drag down pulls the picture away: past 120 px it closes
    }
  }
  function te(e) {
    if (g && !g.pinch && g.moved && scale === 1 && e.touches.length === 0) {
      if (ty > 120) { app.image = null; g = null; return }
      ty = 0
    }
    if (g && !g.pinch && !g.moved && e.touches.length === 0) {
      const now = Date.now()
      if (now - lastTap < 300) {
        if (scale > 1) reset()
        else { const r = e.currentTarget.getBoundingClientRect(); const c = e.changedTouches[0]; scale = 2.5; tx = (r.left + r.width / 2 - c.clientX) * 1.5; ty = (r.top + r.height / 2 - c.clientY) * 1.5 }
        lastTap = 0
      } else lastTap = now
    }
    if (e.touches.length === 0) g = null
    else ts(e)
  }
  $effect(() => {
    const path = app.image
    url = ''; err = ''; size = 0; dims = ''; reset()
    if (!path) return
    let u = '', gone = false
    apiBlob('/api/raw?' + qs({ path })).then((b) => { if (gone) return; size = b.size; u = URL.createObjectURL(b); url = u }).catch((e) => { if (!gone) err = e.message })
    return () => { gone = true; if (u) URL.revokeObjectURL(u) }
  })
  const kb = (n) => (n < 1024 ? `${n} B` : n < 1048576 ? `${(n / 1024).toFixed(0)} KB` : `${(n / 1048576).toFixed(1)} MB`)
  const name = $derived(app.image?.split('/').pop() || '')
</script>

{#if app.image}
  <div class="viewer" data-testid="image-viewer">
    <div class="head">
      <Icon n="img" class="acc" /><span class="ell nm">{name}</span>
      <span class="dim meta">{dims}{dims && size ? ' · ' : ''}{size ? kb(size) : ''}</span>
      <button class="x" data-testid="image-close" onclick={() => (app.image = null)}><Icon n="left" />editor</button>
    </div>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="body" data-testid="image-body" ontouchstart={ts} ontouchmove={tm} ontouchend={te} ondblclick={() => (scale > 1 ? reset() : (scale = 2.5))}>
      {#if err}<div class="note">{err}</div>
      {:else if url}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <img src={url} alt={name} draggable="false" style="transform: translate({tx}px, {ty}px) scale({scale}); opacity: {scale === 1 && ty > 0 ? Math.max(0.3, 1 - ty / 300) : 1}" onload={(e) => (dims = `${e.currentTarget.naturalWidth}×${e.currentTarget.naturalHeight}`)}>
      {:else}<div class="note">loading…</div>{/if}
    </div>
  </div>
{/if}

<style>
  .viewer { position: absolute; inset: 0; z-index: 6; display: flex; flex-direction: column; background: var(--hx-bg); }
  .head { display: flex; align-items: center; gap: 6px; height: 32px; padding-left: 8px; border-bottom: 1px solid var(--hx-border); flex-shrink: 0; background: var(--hx-panel); }
  .nm { font-weight: 600; min-width: 0; }
  .meta { font-size: 10px; white-space: nowrap; margin-left: auto; }
  .x { height: 32px; padding: 0 10px; display: flex; align-items: center; gap: 4px; background: var(--hx-accent); color: var(--ink); font-weight: 600; }
  .body { flex: 1; min-height: 0; overflow: hidden; display: grid; place-items: center; padding: 8px; touch-action: none;
    /* a checkerboard, so transparent pixels read as transparent */
    background: repeating-conic-gradient(var(--hx-night) 0 25%, var(--hx-bg) 0 50%) 0 0 / 16px 16px; }
  .body img { max-width: 100%; max-height: 100%; transform-origin: center; will-change: transform; user-select: none; -webkit-user-select: none; }
  .note { color: var(--hx-muted); font-size: 11px; background: var(--hx-bg); padding: 6px 8px; }
</style>
