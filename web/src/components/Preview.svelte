<script>
  // Markdown preview of the current buffer, like helide's preview pane: rendered on the server from
  // the buffer itself (unsaved edits included) and refreshed as it changes. Links into the project
  // open in the editor; images load through /api/raw.
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { apiBlob, qs } from '../lib/api.js'
  import Icon from './Icon.svelte'
  let body = $state()
  const doc = $derived(editor.view?.doc)
  // ask again when the buffer changes (a little debounce while typing)
  let t = 0
  $effect(() => {
    if (!app.preview) return
    doc?.id; doc?.rev
    clearTimeout(t)
    t = setTimeout(() => editor.send({ t: 'preview' }), editor.preview ? 250 : 0)
    return () => clearTimeout(t)
  })
  const p = $derived(app.preview && editor.preview?.id === doc?.id ? editor.preview : null)
  // images: fetched with the guard header, shown from blob URLs
  $effect(() => {
    p?.html
    if (!body) return
    const urls = []
    for (const img of body.querySelectorAll('img[src^="hxgo-img:"]')) {
      const path = img.getAttribute('src').slice('hxgo-img:'.length)
      img.removeAttribute('src')
      apiBlob('/api/raw?' + qs({ path })).then((b) => { const u = URL.createObjectURL(b); urls.push(u); img.src = u }).catch(() => (img.alt = `${img.alt || path} (not found)`))
    }
    return () => urls.forEach((u) => URL.revokeObjectURL(u))
  })
  function click(e) {
    const a = e.target.closest('a')
    if (!a) return
    const href = a.getAttribute('href') || ''
    if (href.startsWith('#')) return
    e.preventDefault()
    if (href.startsWith('hxgo-file:')) {
      const [path, frag] = href.slice('hxgo-file:'.length).split('#')
      const line = /^L(\d+)/.exec(frag || '')
      app.preview = false
      app.openFile(path, line ? Number(line[1]) - 1 : undefined)
    } else window.open(href, '_blank', 'noopener')
  }
  const close = () => (app.preview = false)
</script>

{#if app.preview}
  <div class="preview" data-testid="preview">
    <div class="head">
      <Icon n="doc" class="acc" /><span class="ell nm">{doc?.name || ''}</span>
      {#if doc?.modified}<span class="dim mod">unsaved edits shown</span>{/if}
      <button class="x" data-testid="preview-close" onclick={close}><Icon n="left" />editor</button>
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="body md" bind:this={body} onclick={click}>
      {#if p}{@html p.html}{:else}<div class="dim">rendering…</div>{/if}
    </div>
  </div>
{/if}

<style>
  .preview { position: absolute; inset: 0; z-index: 6; display: flex; flex-direction: column; background: var(--hx-bg); }
  .head { display: flex; align-items: center; gap: 6px; height: 32px; padding-left: 8px; border-bottom: 1px solid var(--hx-border); flex-shrink: 0; background: var(--hx-panel); }
  .nm { font-weight: 600; min-width: 0; }
  .mod { font-size: 10px; margin-left: auto; white-space: nowrap; }
  .x { height: 32px; padding: 0 10px; display: flex; align-items: center; gap: 4px; background: var(--hx-accent); color: var(--ink); font-weight: 600; margin-left: auto; }
  .mod + .x { margin-left: 0; }
  .body { flex: 1; min-height: 0; overflow-y: auto; padding: 10px 12px 40px; font-size: 13px; line-height: 1.55; overflow-wrap: anywhere; }
  .md :global(h1), .md :global(h2), .md :global(h3), .md :global(h4) { color: var(--hx-accent); line-height: 1.3; margin: 1.1em 0 .4em; }
  .md :global(h1) { font-size: 18px; } .md :global(h2) { font-size: 16px; } .md :global(h3) { font-size: 14px; } .md :global(h4) { font-size: 13px; }
  .md :global(h1:first-child), .md :global(h2:first-child) { margin-top: 0; }
  .md :global(p), .md :global(ul), .md :global(ol), .md :global(pre), .md :global(table), .md :global(blockquote) { margin: 0 0 .8em; }
  .md :global(ul), .md :global(ol) { padding-left: 1.4em; }
  .md :global(a) { color: var(--hx-accent); text-decoration: underline; text-underline-offset: 2px; }
  .md :global(code) { background: var(--hx-night); padding: 0 3px; font-size: 12px; }
  .md :global(pre) { background: var(--hx-night); padding: 8px; overflow-x: auto; border-left: 2px solid var(--hx-border); }
  .md :global(pre code) { background: none; padding: 0; }
  .md :global(blockquote) { border-left: 2px solid var(--hx-accent); padding-left: 10px; color: var(--hx-muted); }
  .md :global(table) { border-collapse: collapse; display: block; overflow-x: auto; }
  .md :global(th), .md :global(td) { border: 1px solid var(--hx-border); padding: 3px 8px; text-align: left; }
  .md :global(th) { background: var(--hx-panel); }
  .md :global(hr) { border: 0; border-top: 1px solid var(--hx-border); margin: 1.2em 0; }
  .md :global(img) { max-width: 100%; }
  .md :global(input[type=checkbox]) { margin: 0 6px 0 0; vertical-align: middle; }
</style>
