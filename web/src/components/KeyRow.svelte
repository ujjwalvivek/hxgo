<script>
  // Insert mode: one row of code keys above the native keyboard.
  import { editor } from '../lib/editor.svelte.js'
  import { keep } from '../lib/keyboard.js'
  let { onEsc } = $props()
  const keys = [['Tab', () => editor.key('Tab'), 'Tab'], ['◀', () => editor.key('Left'), 'Left'], ['▶', () => editor.key('Right'), 'Right'],
    ...['(', ')', '{', '}', '[', ']', ';', '"', "'", ':', '=', '<', '>', '&', '|', '!', '_', '-', '`', '#', '$', '\\'].map((ch) => [ch, () => editor.input(ch), ch]),
    ['▲', () => editor.key('Up'), 'Up'], ['▼', () => editor.key('Down'), 'Down'], ['⇤', () => editor.key('Home'), 'Home'], ['⇥', () => editor.key('End'), 'End']]
</script>

<div class="row" data-testid="keyrow">
  <button data-key="Esc" class="esc" onpointerdown={keep} onclick={onEsc}>Esc</button>
  <div class="scroll">{#each keys as [l, f, id]}<button data-key={id} class="k" onpointerdown={keep} onclick={f}>{l}</button>{/each}</div>
</div>

<style>
  .row { flex-shrink: 0; display: flex; gap: var(--gap); padding: 4px; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .esc { flex-shrink: 0; height: var(--key-h); min-width: 52px; background: var(--hx-accent-dk); font-size: 13px; font-weight: 600; }
  .scroll { display: flex; gap: var(--gap); overflow-x: auto; min-width: 0; }
  .k { flex-shrink: 0; height: var(--key-h); min-width: 36px; padding: 0 6px; background: var(--hx-surface); border: 1px solid var(--hx-border); font-size: 14px; }
</style>
