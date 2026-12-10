<script>
  // Full-screen image viewer: images from the tree, the switcher or a link open here instead of as
  // text. Tap the picture to switch between fitting the screen and its real size (scroll to pan).
  import { apiBlob, qs } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'
  import Icon from './Icon.svelte'
  let url = $state(''), err = $state(''), size = $state(0), dims = $state(''), full = $state(false)
  $effect(() => {
    const path = app.image
    url = ''; err = ''; size = 0; dims = ''; full = false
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
    <div class="body" class:full>
      {#if err}<div class="note">{err}</div>
      {:else if url}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <img src={url} alt={name} onload={(e) => (dims = `${e.currentTarget.naturalWidth}×${e.currentTarget.naturalHeight}`)} onclick={() => (full = !full)}>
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
  .body { flex: 1; min-height: 0; overflow: auto; display: grid; place-items: center; padding: 8px;
    /* a checkerboard, so transparent pixels read as transparent */
    background: repeating-conic-gradient(var(--hx-night) 0 25%, var(--hx-bg) 0 50%) 0 0 / 16px 16px; }
  .body img { max-width: 100%; max-height: 100%; image-rendering: auto; }
  .body.full { place-items: start; }
  .body.full img { max-width: none; max-height: none; image-rendering: pixelated; }
  .note { color: var(--hx-muted); font-size: 11px; background: var(--hx-bg); padding: 6px 8px; }
</style>
