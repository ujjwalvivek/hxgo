<script>
  // Space menu: the commands that don't fit on the pad, plus the buffer list.
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { onClose, onInsert } = $props()
  let obj = $state(null) // 'mi' | 'ma' while choosing a text object
  const run = (name) => () => { editor.cmd(name); onClose() }
  const ins = (name) => () => onInsert(name)
  const items = [
    ['a', 'append', ins('append_mode')], ['A', 'line end', ins('insert_at_line_end')], ['I', 'line start', ins('insert_at_line_start')], ['o', 'open below', ins('open_below')],
    ['O', 'open above', ins('open_above')], ['P', 'paste before', run('paste_before')], ['>', 'indent', run('indent')], ['<', 'unindent', run('unindent')],
    ['C-c', 'comment', run('toggle_comments')], ['*', 'search sel', run('search_selection')], ['N', 'prev', run('search_prev')], [';', 'collapse', run('collapse_selection')],
    [',', 'primary', run('keep_primary_selection')], ['A-;', 'flip', run('flip_selections')], ['mm', 'bracket', run('match_brackets')], ['e', 'word end', run('move_next_word_end')],
    ['mi', 'inside…', () => (obj = 'inner')], ['ma', 'around…', () => (obj = 'around')], ['A-n', 'next sibling', run('select_next_sibling')], ['A-p', 'prev sibling', run('select_prev_sibling')],
    ['0', 'line start', run('goto_line_start')], ['^', 'first char', run('goto_first_nonwhitespace')], ['$', 'line end', run('goto_line_end')], ['C-b', 'page up', run('page_up')],
    ['C-u', 'half up', run('half_page_up')], ['C-d', 'half down', run('half_page_down')], ['C-f', 'page down', run('page_down')], ['b', 'buffers', () => editor.listBuffers()],
  ]
  const objs = [['w', 'word'], ['W', 'WORD'], ['p', 'para'], ['(', '( )'], ['[', '[ ]'], ['{', '{ }'], ['<', '< >'], ['"', '" "'], ["'", "' '"], ['`', '` `'], ['f', 'function'], ['t', 'type'], ['a', 'argument'], ['c', 'comment']]
</script>

<div class="menu">
  <div class="head"><span class="cap">{editor.buffers ? 'buffers' : obj ? `select ${obj}` : 'space menu'}</span>
    <button class="x" onpointerdown={keep} onclick={() => { editor.buffers = null; obj ? (obj = null) : onClose() }}>{#if obj || editor.buffers}back{:else}<Icon n="times" />{/if}</button></div>
  {#if editor.buffers}
    <div class="list">
      {#each editor.buffers as b}
        <button class="buf" class:on={b.current} onclick={() => { editor.open(b.path); editor.buffers = null; onClose() }}><span class="ell">{b.path || b.name}</span>{#if b.modified}<span class="acc">[+]</span>{/if}</button>
      {:else}<div class="dim">loading…</div>{/each}
    </div>
  {:else if obj}
    <div class="grid">{#each objs as [ch, l]}<button class="k key" onpointerdown={keep} onclick={() => { editor.cmd(`select_textobject_${obj}:${ch}`); obj = null; onClose() }}><b>{ch}</b><i>{l}</i></button>{/each}</div>
  {:else}
    <div class="grid">{#each items as [k, l, f]}<button class="k key" onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
  {/if}
</div>

<style>
  .menu { flex-shrink: 0; display: flex; flex-direction: column; gap: var(--gap); padding: 0 3px max(3px, env(safe-area-inset-bottom)); background: var(--hx-night); border-top: 1px solid var(--hx-accent); max-height: 60%; }
  .head { display: flex; align-items: center; justify-content: space-between; height: 24px; margin: 0 -3px; padding-left: 7px; border-bottom: 1px solid var(--hx-border); }
  .head .cap { color: var(--hx-accent); font-weight: 600; }
  .x { height: 24px; padding: 0 10px; color: var(--hx-muted); display: grid; place-items: center; }
  .grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--gap); overflow-y: auto; }
  .k { height: var(--key-h); position: relative; display: block; }
  b { position: absolute; left: 5px; top: 2px; font-size: 12px; font-weight: 600; line-height: 16px; color: var(--hx-accent); }
  i { position: absolute; right: 4px; bottom: 2px; font-style: normal; font-size: 8.5px; line-height: 10px; color: var(--hx-muted); white-space: nowrap; }
  .k:active b, .k:active i { color: var(--ink); }
  .list { display: flex; flex-direction: column; overflow-y: auto; }
  .buf { display: flex; justify-content: space-between; gap: 8px; height: var(--row-h); padding: 0 8px; text-align: left; border-bottom: 1px solid var(--hx-surface); }
  .buf.on { background: var(--hx-panel); color: var(--hx-fg); font-weight: 600; border-left: 2px solid var(--hx-accent); }
</style>
