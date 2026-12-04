<script>
  // Normal mode: the two-thumb pad. Never focuses an input (keyboard stays down),
  // except the keys that enter insert mode, which open the keyboard in the same tap.
  import { editor } from '../lib/editor.svelte.js'
  import { term } from '../lib/term.svelte.js'
  import { agentTerm } from '../lib/term.svelte.js'
  import { keep } from '../lib/keyboard.js'
  import { I } from '../lib/icons.js'
  let { onInsert, onPrompt, onMenu, onSheet } = $props()

  const c = (name) => () => editor.cmd(name)
  const modified = $derived(!!editor.view?.doc?.modified)
  const running = $derived(term.blocks.length > 0 && term.blocks.at(-1).exit == null)
  const busy = $derived(agentTerm.conn === 'open')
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
  <div class="g4">
    <button data-cmd="files" class="key t" onpointerdown={keep} onclick={() => onSheet('files')}><span class="ic">{I.files}</span>Files</button>
    <button data-cmd="term" class="key t" onpointerdown={keep} onclick={() => onSheet('term')}><span class="ic">{I.term}</span>Term{#if running}<span class="dot run"></span>{/if}</button>
    <button data-cmd="agent" class="key t" onpointerdown={keep} onclick={() => onSheet('agent')}><span class="ic">{I.agent}</span>Agent{#if busy}<span class="dot on"></span>{/if}</button>
    <button data-cmd="save" class="key t" class:hot={modified} onpointerdown={keep} onclick={() => editor.command('w')}><span class="ic">{I.save}</span>:w{#if modified}<span class="dot"></span>{/if}</button>
  </div>
  <div class="two">
    <div class="g3">{#each move as [k, l, f, id]}<button data-cmd={id} class="key k" onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
    <div class="g3">{#each act as [k, l, f, id]}<button data-cmd={id} class="key k alt" class:ins={id === 'insert_mode'} onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
  </div>
</div>

<style>
  .pad { flex-shrink: 0; display: flex; flex-direction: column; gap: var(--gap); padding: 3px 4px max(3px, env(safe-area-inset-bottom)) 3px;
    background: linear-gradient(180deg, #230B15, var(--hx-night)); border-top: 1px solid var(--hx-border); }
  .g4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--gap); }
  .two { display: flex; gap: var(--gap); }
  .g3 { flex: 1; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--gap); }
  .k { height: var(--key-h); display: flex; flex-direction: column; align-items: center; justify-content: center; }
  .t { height: 30px; display: flex; align-items: center; justify-content: center; gap: 3px; font-size: 12px; font-weight: 600; position: relative; }
  .t .ic { color: var(--hx-accent); }
  .t.hot .ic { color: var(--hx-fg); }
  .dot { position: absolute; top: 3px; right: 3px; width: 5px; height: 5px; background: var(--hx-fg); }
  .dot.run { background: var(--hx-warn); animation: pulse 1s ease-in-out infinite; }
  .dot.on { background: var(--hx-add); }
  .ins { border-color: var(--hx-rose); }
  b { font-size: 12px; font-weight: 600; line-height: 14px; }
  i { font-style: normal; font-size: 8.5px; line-height: 10px; color: var(--hx-muted); }
</style>
