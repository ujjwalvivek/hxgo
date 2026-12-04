<script>
  // Shown on tablets and desktops instead of the editor.
  import Icon from './Icon.svelte'
  const url = location.origin + location.pathname
</script>

<div class="wall" data-testid="phone-only">
  <div class="box">
    <img class="mark" src="/icons/icon.svg" alt="" width="40" height="40">
    <div class="art"><Icon n="desktop" size="30px" class="no" /><span class="link"></span><Icon n="phone" size="30px" class="yes" /></div>
    <div class="ttl">hxgo runs on a phone</div>
    <p>The editor is built for two thumbs and a phone keyboard. Open this address on your phone, then add it to the home screen.</p>
    <div class="url" data-testid="phone-url">{url}</div>
    <div class="note">tablets and desktops get this screen. the session on the PC is untouched.</div>
  </div>
</div>

<style>
  .wall { position: fixed; inset: 0; display: grid; place-items: center; padding: 32px; background: var(--hx-night); }
  .box { width: 100%; max-width: 420px; display: flex; flex-direction: column; gap: 10px; border-left: 3px solid var(--hx-accent); padding: 6px 0 6px 18px; }
  .mark { width: 40px; height: 40px; margin-bottom: 4px; }
  .art { display: flex; align-items: center; gap: 8px; }
  .art :global(.no) { color: var(--hx-dim); } .art :global(.yes) { color: var(--hx-accent); }
  .link { width: 40px; border-top: 1px dashed var(--hx-plum); }
  .ttl { font-size: 16px; font-weight: 600; }
  p { margin: 0; font-size: 12px; line-height: 18px; color: var(--hx-muted); }
  .url { padding: 8px 10px; background: var(--hx-bg); border: 1px solid var(--hx-border); color: var(--hx-fg); font-size: 13px; overflow-wrap: anywhere; user-select: all; }
  .note { font-size: 10px; color: var(--hx-dim); }
</style>
