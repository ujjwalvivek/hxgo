<script>
  // Insert mode: one row of code keys above the native keyboard.
  import { editor } from '../lib/editor.svelte.js'
  import { keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { onEsc } = $props()
  const keys = [['@tab', () => editor.key('Tab'), 'Tab'], ['@left', () => editor.key('Left'), 'Left'], ['@right', () => editor.key('Right'), 'Right'],
    ...['(', ')', '{', '}', '[', ']', ';', '"', "'", ':', '=', '<', '>', '&', '|', '!', '_', '-', '`', '#', '$', '\\'].map((ch) => [ch, () => editor.input(ch), ch]),
    ['@up', () => editor.key('Up'), 'Up'], ['@down', () => editor.key('Down'), 'Down'], ['home', () => editor.key('Home'), 'Home'], ['end', () => editor.key('End'), 'End'], ['paste', () => editor.pasteClipboard(), 'Paste']]
</script>

<div class="row" data-testid="keyrow">
  <button data-key="Esc" class="esc key hot" onpointerdown={keep} onclick={onEsc}>esc</button>
  <div class="scroll">{#each keys as [l, f, id]}<button data-key={id} class="k key" onpointerdown={keep} onclick={f}>{#if l[0] === '@' && l.length > 1}<Icon n={l.slice(1)} />{:else}{l}{/if}</button>{/each}</div>
</div>

<style>
  .row { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .esc { flex-shrink: 0; height: var(--key-h); min-width: 48px; font-size: 13px; font-weight: 600; }
  .scroll { display: flex; gap: var(--gap); overflow-x: auto; min-width: 0; }
  .k { flex-shrink: 0; height: var(--key-h); min-width: 34px; padding: 0 5px; font-size: 14px; display: grid; place-items: center; }
  .k :global(.ico) { color: var(--hx-muted); }
</style>
