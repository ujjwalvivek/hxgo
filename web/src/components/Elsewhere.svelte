<script>
  // One device at a time: shown when the PC says another device holds the session.
  import { gate } from '../lib/api.js'
  import Icon from './Icon.svelte'
  let st = $state(gate.state), by = $state(gate.by), since = $state(gate.since)
  $effect(() => { const f = () => { st = gate.state; by = gate.by; since = gate.since }; gate.listeners.add(f); return () => gate.listeners.delete(f) })
  const ago = $derived.by(() => { if (!since) return ''; const m = Math.round((Date.now() - since) / 60000); return m < 1 ? 'just now' : m < 60 ? `${m} min ago` : `${Math.round(m / 60)} h ago` })
</script>

{#if st !== 'ok'}
  <div class="wall" data-testid="elsewhere" data-state={st}>
    <div class="box">
      <div class="art"><Icon n="phone" size="28px" /><span class="link"></span><Icon n="phone" size="28px" class="other" /></div>
      <div class="ttl">{st === 'evicted' ? 'hxgo moved to another device' : 'hxgo is open on another device'}</div>
      <div class="sub">{by || 'another browser'}{ago ? ` · ${ago}` : ''}</div>
      <p>Only one device can drive the editor at a time. Your files, buffers and terminals are on the PC and carry over as they are.</p>
      <button class="btn pri" data-testid="take-over" onclick={() => gate.takeOver()}><Icon n="ret" />use it here</button>
      <div class="note">the other device will show this screen</div>
    </div>
  </div>
{/if}

<style>
  .wall { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 24px; background: var(--hx-night); }
  .box { width: 100%; max-width: 320px; display: flex; flex-direction: column; gap: 8px; border-left: 3px solid var(--hx-warn); padding: 4px 0 4px 14px; }
  .art { display: flex; align-items: center; gap: 6px; color: var(--hx-muted); margin-bottom: 6px; }
  .art :global(.other) { color: var(--hx-warn); }
  .link { width: 34px; height: 0; border-top: 1px dashed var(--hx-plum); }
  .ttl { font-size: 14px; font-weight: 600; color: var(--hx-fg); }
  .sub { font-size: 11px; color: var(--hx-warn); }
  p { margin: 4px 0 8px; font-size: 11px; line-height: 16px; color: var(--hx-muted); }
  .btn { height: 34px; justify-content: flex-start; }
  .note { font-size: 10px; color: var(--hx-dim); }
</style>
