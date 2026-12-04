<script>
  // Normal mode: the two-thumb pad. Never focuses an input (keyboard stays down),
  // except the keys that enter insert mode, which open the keyboard in the same tap.
  import { editor } from '../lib/editor.svelte.js'
  import { term, agentTerm } from '../lib/term.svelte.js'
  import { keep } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { onInsert, onPrompt, onMenu, onSheet } = $props()

  const c = (name) => () => editor.cmd(name)
  const modified = $derived(!!editor.view?.doc?.modified)
  const running = $derived(term.blocks.length > 0 && term.blocks.at(-1).exit == null)
  const busy = $derived(agentTerm.conn === 'open')
  const move = [
    ['b', 'prev word', c('move_prev_word_start'), 'move_prev_word_start'], ['k', 'up', c('move_line_up'), 'move_line_up'], ['w', 'next word', c('move_next_word_start'), 'move_next_word_start'],
    ['h', 'left', c('move_char_left'), 'move_char_left'], ['j', 'down', c('move_line_down'), 'move_line_down'], ['l', 'right', c('move_char_right'), 'move_char_right'],
    ['A-i', 'shrink', c('shrink_selection'), 'shrink_selection'], ['x', 'line', c('extend_line_below'), 'extend_line_below'], ['A-o', 'grow', c('expand_selection'), 'expand_selection'],
    ['gg', 'top', c('goto_file_start'), 'goto_file_start'], ['%', 'all', c('select_all'), 'select_all'], ['ge', 'end', c('goto_last_line'), 'goto_last_line'],
  ]
  // act legends are coloured by what the verb does to text
  const VERB = { change_selection: 'var(--hx-warn)', delete_selection: 'var(--hx-err)', yank: '#B99AD6', paste_after: '#B99AD6', undo: '#8FC9C4', redo: '#8FC9C4',
    search: 'var(--hx-accent)', search_next: 'var(--hx-accent)', command: 'var(--hx-accent)', goto_definition: '#8FC9C4', insert_mode: 'var(--hx-add)' }
  const act = [
    ['c', 'change', () => onInsert('change_selection'), 'change_selection'], ['d', 'delete', c('delete_selection'), 'delete_selection'], ['y', 'yank', c('yank'), 'yank'],
    ['p', 'paste', c('paste_after'), 'paste_after'], ['u', 'undo', c('undo'), 'undo'], ['U', 'redo', c('redo'), 'redo'],
    ['/', 'search', () => onPrompt('/'), 'search'], ['n', 'next', c('search_next'), 'search_next'], [':', 'command', () => onPrompt(':'), 'command'],
    ['spc', 'menu', () => onMenu(), 'space'], ['gd', 'goto def', c('goto_definition'), 'goto_definition'], ['i', 'insert', () => onInsert('insert_mode'), 'insert_mode'],
  ]
</script>

<div class="pad" data-testid="pad">
  <div class="bar">
    <button data-cmd="files" class="tab" onpointerdown={keep} onclick={() => onSheet('files')}><span class="n">1</span><Icon n="folder" /><span>files</span></button>
    <button data-cmd="term" class="tab" class:live={running} onpointerdown={keep} onclick={() => onSheet('term')}><span class="n">2</span><Icon n="term" /><span>term</span></button>
    <button data-cmd="agent" class="tab" class:up={busy} onpointerdown={keep} onclick={() => onSheet('agent')}><span class="n">3</span><Icon n="agent" /><span>agent</span></button>
    <button data-cmd="save" class="tab w" class:dirty={modified} onpointerdown={keep} onclick={() => editor.command('w')}><Icon n="save" /><span>:w</span></button>
  </div>
  <div class="two">
    <div class="g3">{#each move as [k, l, f, id]}<button data-cmd={id} class="key k" onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
    <div class="g3">{#each act as [k, l, f, id]}<button data-cmd={id} class="key k alt" style={VERB[id] ? `--v:${VERB[id]}` : ''} onpointerdown={keep} onclick={f}><b>{k}</b><i>{l}</i></button>{/each}</div>
  </div>
</div>

<style>
  .pad { flex-shrink: 0; display: flex; flex-direction: column; gap: var(--gap); padding: 0 3px max(3px, env(safe-area-inset-bottom)); background: var(--hx-night); border-top: 1px solid var(--m); }
  /* tmux-style window list: index, glyph, name. state shows in the index cell */
  .bar { display: flex; height: 30px; margin: 0 -3px; border-bottom: 1px solid var(--hx-border); }
  .tab { flex: 1; display: flex; align-items: center; gap: 6px; padding-right: 6px; font-size: 12px; color: var(--hx-muted); border-right: 1px solid var(--hx-border); }
  .tab .n { align-self: stretch; width: 18px; display: grid; place-items: center; font-size: 10px; font-weight: 600; background: var(--hx-surface); color: var(--hx-muted); }
  .tab span:last-child { color: var(--hx-fg); }
  .tab.live .n { background: var(--hx-warn); color: var(--ink); }
  .tab.up .n { background: var(--hx-add); color: var(--ink); }
  .tab.w { flex: 0 0 64px; justify-content: center; padding: 0; border-right: 0; font-weight: 600; }
  .tab.w.dirty { background: var(--m); color: var(--ink); } .tab.w.dirty span { color: var(--ink); }
  .two { display: flex; gap: 4px; }
  .g3 { flex: 1; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--gap); }
  /* keycap legend: the key top-left, what it does bottom-right */
  .k { height: var(--key-h); position: relative; display: block; text-align: left; }
  b { position: absolute; left: 5px; top: 2px; font-size: 13px; font-weight: 600; line-height: 16px; color: var(--v, var(--hx-fg)); }
  i { position: absolute; right: 4px; bottom: 2px; font-style: normal; font-size: 8.5px; line-height: 10px; color: var(--hx-muted); white-space: nowrap; }
  .k:active b, .k:active i { color: var(--ink); }
</style>
