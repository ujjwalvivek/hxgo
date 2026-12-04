<script>
  // Find and replace in the current file. Search runs on the engine; the match count
  // comes back as status.search {pattern, index, total}.
  import { editor } from '../lib/editor.svelte.js'
  import Icon from './Icon.svelte'
  let { onClose } = $props()
  let find = $state(''), repl = $state(''), el = $state()
  $effect(() => { el?.focus() })
  const s = $derived(editor.view?.status?.search)
  const esc = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const pat = $derived(esc(find))
  const count = $derived(!find ? '' : s && s.pattern === pat ? (s.total ? `${s.index || 0}/${s.total}` : 'no match') : '')
  let t = 0
  $effect(() => { const f = find; clearTimeout(t); if (f) t = setTimeout(() => editor.search(esc(f)), 200) })
  $effect(() => () => editor.search(''))
  const go = (back) => find && editor.search(pat, back)
  const replace = (all) => find && editor.replace(find, repl, all)
</script>

<div class="fb" data-testid="findbar">
  <div class="row">
    <Icon n="search" class="li" />
    <input bind:this={el} bind:value={find} data-testid="find-input" placeholder="find" autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint="search"
      onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); go(e.shiftKey) } else if (e.key === 'Escape') onClose() }}>
    <span class="n" data-testid="find-count">{count}</span>
    <button class="b" onclick={() => go(true)} aria-label="Previous"><Icon n="up" /></button>
    <button class="b" onclick={() => go(false)} aria-label="Next"><Icon n="down" /></button>
    <button class="b x" onclick={onClose} aria-label="Close"><Icon n="times" /></button>
  </div>
  <div class="row">
    <Icon n="pencil" class="li" />
    <input bind:value={repl} data-testid="replace-input" placeholder="replace with" autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint="done">
    <button class="t" data-testid="replace-one" disabled={!find} onclick={() => replace(false)}>replace</button>
    <button class="t all" data-testid="replace-all" disabled={!find} onclick={() => replace(true)}>all</button>
  </div>
</div>

<style>
  .fb { flex-shrink: 0; display: flex; flex-direction: column; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .row { display: flex; align-items: center; height: 32px; border-bottom: 1px solid var(--hx-border); }
  .row :global(.li) { margin: 0 6px 0 8px; color: var(--hx-muted); }
  input { flex: 1; min-width: 0; height: 32px; border: 0; background: transparent; outline: none; padding: 0; }
  .n { font-size: 10px; color: var(--hx-muted); padding: 0 6px; white-space: nowrap; }
  .b { width: 34px; height: 32px; display: grid; place-items: center; color: var(--hx-fg); border-left: 1px solid var(--hx-border); }
  .x { color: var(--hx-muted); }
  .t { height: 32px; padding: 0 10px; font-size: 11px; color: var(--hx-accent); border-left: 1px solid var(--hx-border); }
  .t.all { background: var(--hx-accent); color: var(--ink); font-weight: 600; border-left: 0; }
</style>
