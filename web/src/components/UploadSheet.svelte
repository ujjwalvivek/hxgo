<script>
  // The upload sheet: pick from Photos, take a photo, pick files, or take the clipboard's image;
  // see what's chosen; then send. For the agent (attach to the prompt) or a Files folder.
  import { app } from '../lib/app.svelte.js'
  import { upload } from '../lib/api.js'
  import { placeImages, named } from '../lib/images.js'
  import { pasteImage } from '../lib/clip.js'
  import Icon from './Icon.svelte'
  let files = $state.raw([])
  let busy = $state(false)
  let photos = $state(), camera = $state(), any = $state()
  const target = $derived(app.upload)
  const forAgent = $derived(target?.kind === 'agent')
  $effect(() => { if (target) { files = []; busy = false } })
  const add = (list) => { files = [...files, ...[...list].map(named)] }
  async function paste() { const f = await pasteImage(); if (f) add([f]); else app.say('no image on the clipboard', 'warn') }
  // swipe the sheet down to close it
  let y0 = null, dragY = $state(0)
  const sts = (e) => { y0 = e.touches[0].clientY }
  const stm = (e) => { if (y0 != null) dragY = Math.max(0, e.touches[0].clientY - y0) }
  const ste = () => { if (dragY > 90) app.upload = null; dragY = 0; y0 = null }
  const size = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`)
  async function send() {
    busy = true
    if (forAgent) await placeImages(files, 'agent')
    else {
      for (const f of files) { try { const r = await upload(f, target.dir); app.say(`uploaded ${r.wire}`) } catch (e) { app.say(`upload: ${e.message}`, 'error') } }
      app.loadTree(target.dir.split('/')[0])
    }
    busy = false
    app.upload = null
  }
</script>

{#if target}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={() => (app.upload = null)}></div>
  <div class="sheet" data-testid="upload-sheet" style="transform: translateY({dragY}px)">
    <div class="grab" ontouchstart={sts} ontouchmove={stm} ontouchend={ste}></div>
    <div class="hd" ontouchstart={sts} ontouchmove={stm} ontouchend={ste}><span class="ell">{forAgent ? 'attach to the agent' : `upload to ${target.dir}`}</span><button class="x" onclick={() => (app.upload = null)} aria-label="Close"><Icon n="times" /></button></div>
    <div class="src">
      <button onclick={() => photos.click()}><Icon n="img" />photos</button>
      <button onclick={() => camera.click()}><Icon n="img" />camera</button>
      <button onclick={() => any.click()}><Icon n="folder" />{forAgent ? 'images' : 'files'}</button>
      <button onclick={paste}><Icon n="doc" />paste</button>
    </div>
    <input bind:this={photos} type="file" accept="image/*" multiple hidden data-testid="upload-photos" onchange={(e) => { add(e.currentTarget.files); e.currentTarget.value = '' }}>
    <input bind:this={camera} type="file" accept="image/*" capture="environment" hidden onchange={(e) => { add(e.currentTarget.files); e.currentTarget.value = '' }}>
    <input bind:this={any} type="file" accept={forAgent ? 'image/*' : undefined} multiple hidden data-testid="upload-files" onchange={(e) => { add(e.currentTarget.files); e.currentTarget.value = '' }}>
    {#if files.length}
      <div class="list">
        {#each files as f, i}<div class="f"><span class="ell">{f.name}</span><span class="dim">{size(f.size)}</span><button onclick={() => (files = files.filter((_, j) => j !== i))} aria-label="Remove"><Icon n="times" /></button></div>{/each}
      </div>
    {:else}<div class="dim note">nothing chosen yet</div>{/if}
    <button class="btn pri go" data-testid="upload-send" disabled={!files.length || busy} onclick={send}>{busy ? 'sending…' : `${forAgent ? 'attach' : 'upload'} ${files.length || ''}`}</button>
  </div>
{/if}

<style>
  .scrim { position: absolute; inset: 0; z-index: 9; background: var(--hx-scrim); }
  .sheet { position: absolute; left: 0; right: 0; bottom: 0; z-index: 10; background: var(--hx-bg); border-top: 2px solid var(--hx-accent); padding: 0 8px 10px; display: flex; flex-direction: column; gap: 6px; max-height: 70%; }
  .grab { height: 14px; margin: 0 -8px; display: grid; place-items: center; touch-action: none; }
  .grab::after { content: ''; width: 36px; height: 3px; background: var(--hx-border); }
  .hd { touch-action: none; display: flex; align-items: center; height: 34px; font-weight: 600; }
  .hd .ell { flex: 1; min-width: 0; }
  .x { width: 34px; height: 34px; display: grid; place-items: center; color: var(--hx-muted); }
  .src { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--gap); }
  .src button { height: 54px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; background: var(--hx-surface); border: 1px solid var(--hx-border); font-size: 11px; }
  .src button :global(.ico) { color: var(--hx-accent); }
  .list { overflow-y: auto; display: flex; flex-direction: column; border: 1px solid var(--hx-border); }
  .f { display: flex; align-items: center; gap: 8px; height: 30px; padding-left: 8px; border-bottom: 1px solid var(--hx-surface); font-size: 11px; }
  .f .ell { flex: 1; min-width: 0; }
  .f button { width: 30px; height: 30px; display: grid; place-items: center; color: var(--hx-muted); }
  .note { font-size: 11px; padding: 4px 2px; }
  .go { height: 36px; }
</style>
