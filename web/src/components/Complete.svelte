<script>
  // Language-server completions above the insert key row. Taps keep the keyboard up.
  import { editor } from '../lib/editor.svelte.js'
  import { keep } from '../lib/keyboard.js'
  const KIND = { 1: 'txt', 2: 'mth', 3: 'fn', 4: 'new', 5: 'fld', 6: 'var', 7: 'cls', 8: 'ifc', 9: 'mod', 10: 'prp', 11: 'unt', 12: 'val', 13: 'enm', 14: 'kw', 15: 'snp', 16: 'clr', 17: 'fil', 18: 'ref', 19: 'dir', 20: 'mbr', 21: 'cst', 22: 'st', 23: 'evt', 24: 'op', 25: 'tp' }
  const kind = (k) => (typeof k === 'number' ? KIND[k] : String(k || '').toLowerCase().replace(/^(function|method)$/, 'fn').slice(0, 3)) || ''
  const c = $derived(editor.completion)
</script>

{#if c}
  <div class="cmp" data-testid="completion">
    {#each c.items.slice(0, 30) as it, i}
      <button class="it" class:first={i === 0} data-testid="completion-item" onpointerdown={keep} onclick={() => editor.acceptCompletion(i)}>
        <span class="k">{kind(it.kind)}</span><span class="ell lbl">{it.label}</span>{#if it.detail}<span class="ell det">{it.detail}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .cmp { flex-shrink: 0; max-height: 132px; overflow-y: auto; display: flex; flex-direction: column; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .it { display: flex; align-items: center; gap: 6px; min-height: 26px; padding-right: 8px; text-align: left; border-bottom: 1px solid var(--hx-bg); }
  .it.first { background: var(--hx-panel); }
  .k { width: 30px; align-self: stretch; display: grid; place-items: center; flex-shrink: 0; font-size: 9px; color: var(--hx-muted); background: var(--hx-bg); }
  .lbl { font-size: 12px; color: var(--hx-fg); flex-shrink: 0; max-width: 60%; }
  .det { flex: 1; font-size: 10px; color: var(--hx-muted); text-align: right; }
</style>
