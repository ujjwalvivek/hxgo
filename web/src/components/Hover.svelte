<script>
  // Hover docs from the language server, shown over the bottom of the editor. Tap to close.
  import { editor } from '../lib/editor.svelte.js'
  import Icon from './Icon.svelte'
  // light markdown: fenced code stays monospace blocks, the rest is plain text
  const blocks = $derived((editor.hover || '').split(/```[\w-]*\n?/).map((t, i) => ({ code: i % 2 === 1, t: t.replace(/\n+$/, '') })).filter((b) => b.t.trim()))
</script>

{#if editor.hover}
  <button class="hov" data-testid="hover" onclick={() => (editor.hover = null)}>
    <span class="hd"><span>hover</span><Icon n="times" size="11px" /></span>
    {#each blocks as b}<span class:code={b.code} class="b">{b.t}</span>{/each}
  </button>
{/if}

<style>
  .hov { position: absolute; left: 4px; right: 4px; bottom: 4px; z-index: 4; max-height: 45%; overflow-y: auto; display: flex; flex-direction: column; gap: 4px;
    padding: 0 8px 8px; text-align: left; background: var(--hx-night); border: 1px solid var(--hx-border); border-left: 3px solid var(--hx-accent); }
  .hd { position: sticky; top: 0; display: flex; justify-content: space-between; align-items: center; height: 22px; font-size: 10px; color: var(--hx-muted); background: var(--hx-night); }
  .b { font-size: 11px; line-height: 16px; white-space: pre-wrap; overflow-wrap: anywhere; color: var(--hx-muted); }
  .b.code { color: var(--hx-fg); padding: 4px 6px; background: var(--hx-bg); }
</style>
