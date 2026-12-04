<script>
  // Normal mode: the two-thumb pad. Never focuses an input (keyboard stays down),
  // except the keys that enter insert mode, which open the keyboard in the same tap.
  import { editor } from '../lib/editor.svelte.js'
  import { keep } from '../lib/keyboard.js'
  let { onInsert, onPrompt, onMenu, onSheet } = $props()

  const c = (name) => () => editor.cmd(name)
  const top = [
    ['Files', () => onSheet('files'), 'files'],
    ['Term', () => onSheet('term'), 'term'],
    ['Agent', () => onSheet('agent'), 'agent'],
    [':w save', () => editor.command('w'), 'save'],
  ]
  const move = [
    ['b', 'word ◀', c('move_prev_word_start'), 'move_prev_word_start'], ['k', 'up', c('move_line_up'), 'move_line_up'], ['w', 'word ▶', c('move_next_word_start'), 'move_next_word_start'],
    ['h', 'left', c('move_char_left'), 'move_char_left'], ['j', 'down', c('move_line_down'), 'move_line_down'], ['l', 'right', c('move_char_right'), 'move_char_right'],
    ['⌥i', 'shrink', c('shrink_selection'), 'shrink_selection'], ['x', 'line', c('extend_line_below'), 'extend_line_below'], ['⌥o', 'grow', c('expand_selection'), 'expand_selection'],
    ['gg', 'top', c('goto_file_start'), 'goto_file_start'], ['%', 'all', c('select_all'), 'select_all'], ['ge', 'end', c('goto_last_line'), 'goto_last_line'],
  ]
  const act = [
    ['c', 'change', () => onInsert('change_selection'), 'change_selection'], ['d', 'delete', c('delete_selection'), 'delete_selection'], ['y', 'yank', c('yank'), 'yank'],
    ['p', 'paste', c('paste_after'), 'paste_after'], ['u', 'undo', c('undo'), 'undo'], ['U', 'redo', c('redo'), 'redo'],
    ['/', 'search', () => onPrompt('/'), 'search'], ['n', 'next', c('search_next'), 'search_next'], [':', 'command', () => onPrompt(':'), 'command'],
    ['␣', 'menu', () => onMenu(), 'space'], ['gd', 'goto def', c('goto_definition'), 'goto_definition'], ['i', 'insert', () => onInsert('insert_mode'), 'insert_mode'],
  ]
</script>

<div class="pad" data-testid="pad">
  <div class="g4">{#each top as [l, f, id]}<button data-cmd={id} class="k top" onpointerdown={keep} onclick={f}>{l}</button>{/each}</div>
  <div class="two">
    <div class="g3">{#each move as [k, l, f, id]}<button data-cmd={id} class="k" onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
    <div class="g3">{#each act as [k, l, f, id]}<button data-cmd={id} class="k act" onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
  </div>
</div>

<style>
  .pad { flex-shrink: 0; display: flex; flex-direction: column; gap: var(--gap); padding: 3px 4px max(3px, env(safe-area-inset-bottom)) 3px; background: var(--hx-night); border-top: 1px solid var(--hx-border); }
  .g4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--gap); }
  .two { display: flex; gap: var(--gap); }
  .g3 { flex: 1; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--gap); }
  .k { height: var(--key-h); display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0; background: var(--hx-surface); border: 1px solid var(--hx-border); color: var(--hx-fg); }
  .k.top { height: 30px; font-size: 12px; font-weight: 600; flex-direction: row; }
  .k.act { background: var(--hx-panel); color: var(--hx-accent); }
  b { font-size: 12px; font-weight: 600; line-height: 14px; }
  i { font-style: normal; font-size: 8.5px; line-height: 10px; color: var(--hx-muted); }
</style>
