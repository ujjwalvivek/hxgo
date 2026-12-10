<script module>
  // Typed text reaches the switcher through the keyboard sink (no real input, so the
  // iOS keyboard opens in the same tap as spc and never zooms).
  export const sw = $state({ q: '', go: null })
  export const switchSink = {
    text: (s) => { if (s === '\n') sw.go?.(); else sw.q += s },
    key: (k) => { if (k === 'Backspace') sw.q = sw.q.slice(0, -1); else if (k === 'Enter') sw.go?.(); else if (k === 'Escape') sw.close?.() },
    ctrl: () => {},
  }
</script>

<script>
  // Quick switcher on spc, like Helix's space pickers folded into one: open buffers,
  // commands, repos under .devlogs and every file, fuzzy ranked on the PC (/api/switch).
  import { api } from '../lib/api.js'
  import { editor } from '../lib/editor.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { ui } from '../lib/ui.svelte.js'
  import { keep, focusKeyboard } from '../lib/keyboard.js'
  import Icon from './Icon.svelte'
  let { onClose, onInsert, onGrid, onSheet, onFind } = $props()

  const run = (name) => () => editor.cmd(name)
  const ins = (name) => () => onInsert(name)
  // [label, key, action]: everything the pad doesn't have, plus the sheets
  const COMMANDS = [
    ['save', ':w', () => editor.command('w')], ['find and replace', '/', () => onFind()], ['files', '1', () => onSheet('files')], ['git', '', () => { app.tab = 'git'; onSheet('files') }],
    ['terminal', '2', () => onSheet('term')], ['agent', '3', () => onSheet('agent')], ['key grid', 'spc g', () => onGrid()],
    ['append', 'a', ins('append_mode')], ['insert at line end', 'A', ins('insert_at_line_end')], ['insert at line start', 'I', ins('insert_at_line_start')],
    ['open line below', 'o', ins('open_below')], ['open line above', 'O', ins('open_above')], ['paste before', 'P', run('paste_before')],
    ['paste from clipboard', 'C-v', () => editor.pasteClipboard()], ['copy selection to clipboard', 'y', () => editor.yank()],
    ['indent', '>', run('indent')], ['unindent', '<', run('unindent')], ['toggle comment', 'C-c', run('toggle_comments')],
    ['search selection', '*', run('search_selection')], ['previous match', 'N', run('search_prev')], ['collapse selection', ';', run('collapse_selection')],
    ['keep primary selection', ',', run('keep_primary_selection')], ['flip selection', 'A-;', run('flip_selections')], ['match bracket', 'mm', run('match_brackets')],
    ['next sibling', 'A-n', run('select_next_sibling')], ['previous sibling', 'A-p', run('select_prev_sibling')],
    ['goto line start', '0', run('goto_line_start')], ['goto first char', '^', run('goto_first_nonwhitespace')], ['goto line end', '$', run('goto_line_end')],
    ['page up', 'C-b', run('page_up')], ['page down', 'C-f', run('page_down')], ['half page up', 'C-u', run('half_page_up')], ['half page down', 'C-d', run('half_page_down')],
    ['next buffer', 'swipe left', () => editor.cycleBuffer(1)], ['previous buffer', 'swipe right', () => editor.cycleBuffer(-1)],
    ['toggle haptics', '', () => { ui.haptics = !ui.haptics; editor.msg = { level: 'info', text: `haptics ${ui.haptics ? 'on' : 'off'}`, at: Date.now() } }],
    ['toggle theme (paper, rose)', '', () => { ui.theme = ui.theme === 'rose' ? 'paper' : 'rose'; editor.msg = { level: 'info', text: `theme ${ui.theme}`, at: Date.now() } }],
    ['markdown preview', '', () => (app.preview = true)],
    ['server log', ':log-open', () => editor.command('log-open')],
    ['hover docs', '', () => editor.cmd('hover')], ['goto definition', 'gd', run('goto_definition')],
    ['reload file', ':reload', () => editor.command('reload')], ['close buffer', ':bc', () => editor.command('bc')],
  ]

  let buffers = $state.raw([])
  let found = $state.raw(null)  // null = nothing typed
  let busy = $state(false)
  let sel = $state(0)
  sw.q = ''

  api('/api/buffers').then((r) => (buffers = (Array.isArray(r) ? r : r?.items || []).map((b) => ({ ...b, kind: 'buffer', label: b.path || b.name })))).catch(() => {})
  if (!app.repos) app.loadRepos()

  const extras = $derived([...buffers.map((b) => ({ kind: 'buffer', label: b.label, id: b.id, path: b.path, modified: b.modified, current: b.current })),
    ...COMMANDS.map(([label, key], i) => ({ kind: 'command', label, key, cmd: i }))])

  let t = 0, gen = 0
  let foundFor = ''     // the query `found` answers
  let goWanted = false  // Enter pressed before the results for what was typed came back
  $effect(() => {
    const q = sw.q.trim(), ex = extras
    clearTimeout(t); sel = 0
    if (!q) { found = null; return }
    const g = ++gen
    t = setTimeout(async () => {
      busy = true
      try { const r = await api('/api/switch', { q, limit: 40, extra: ex }); if (g === gen) found = exactFirst(r.items || [], q) }
      catch { if (g === gen) found = exactFirst(ex.filter((x) => x.label.toLowerCase().includes(q.toLowerCase())), q) }
      finally { if (g === gen) { busy = false; foundFor = q; if (goWanted) { goWanted = false; pick(found?.[0]) } } }
    }, 90)
  })

  // a command typed out in full ("save", "next buffer") is what Enter runs, ahead of fuzzy file hits
  function exactFirst(items, q) {
    const i = items.findIndex((x) => x.kind === 'command' && x.label.toLowerCase() === q.toLowerCase())
    return i > 0 ? [items[i], ...items.slice(0, i), ...items.slice(i + 1)] : items
  }

  // nothing typed: buffers, then repos, then the commands
  const idle = $derived([...buffers, ...(app.repos || []).map((r) => ({ kind: 'repo', label: r.name, project: r.name, branch: r.branch })),
    ...COMMANDS.slice(0, 6).map(([label, key], i) => ({ kind: 'command', label, key, cmd: i }))])
  const list = $derived(found ?? idle)

  function pick(it) {
    if (!it) return
    onClose()
    if (it.kind === 'buffer') { if (it.id != null) editor.send({ t: 'switch', id: it.id }); else editor.open(it.path) }
    else if (it.kind === 'file') app.openFile(it.path)
    else if (it.kind === 'repo') { app.pick(it.project); app.gitRepo = it.project; ui.expanded = [...new Set([...(ui.expanded || []), it.project])]; app.tab = 'files'; onSheet('files') }
    else if (it.kind === 'command') COMMANDS[it.cmd]?.[2]()
  }
  // Enter right after typing runs the top result for what was typed, not the list still on screen
  sw.go = () => { if (sw.q.trim() && foundFor !== sw.q.trim()) { goWanted = true; return } pick(list[sel]) }
  sw.close = () => onClose()

  const ICON = { buffer: 'doc', file: 'file', repo: 'repo', command: 'right' }
  function parts(label, idx) {
    if (!idx?.length) return [{ s: label, m: false }]
    const set = new Set(idx), out = []
    for (let i = 0; i < label.length; i++) { const m = set.has(i); if (out.length && out.at(-1).m === m) out.at(-1).s += label[i]; else out.push({ s: label[i], m }) }
    return out
  }
  const KIND = { buffer: 'open', file: 'file', repo: 'repo', command: 'cmd' }
</script>

<div class="sw" data-testid="switcher">
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="q" onpointerdown={keep} onclick={() => focusKeyboard(switchSink)}>
    <Icon n="search" class="qi" />
    <span class="txt" data-testid="switch-q">{sw.q}<span class="caret"></span>{#if !sw.q}<span class="ph">files, buffers, repos, commands</span>{/if}</span>
    {#if busy}<Icon n="spin" spin class="qi" />{/if}
    <button class="x" onpointerdown={keep} onclick={onClose} aria-label="Close"><Icon n="times" /></button>
  </div>
  <div class="list">
    {#each list as it, i (it.kind + (it.id ?? '') + it.label + i)}
      <button class="it" class:on={i === sel} data-testid="switch-item" data-kind={it.kind} onpointerdown={keep} onclick={() => pick(it)}>
        <span class="k k-{it.kind}">{KIND[it.kind] || it.kind}</span>
        <Icon n={ICON[it.kind] || 'file'} class="ii" />
        <span class="ell lbl">{#each parts(it.label, it.indices) as p}<span class:m={p.m}>{p.s}</span>{/each}</span>
        {#if it.modified}<span class="mod">[+]</span>{/if}
        {#if it.key}<span class="key-h">{it.key}</span>{:else if it.branch}<span class="key-h">{it.branch}</span>{:else if it.project && it.kind === 'file'}<span class="key-h">{it.project}</span>{/if}
      </button>
    {:else}
      <div class="none">{sw.q ? 'no match' : 'loading…'}</div>
    {/each}
  </div>
</div>

<style>
  .sw { flex-shrink: 0; display: flex; flex-direction: column; max-height: 62%; background: var(--hx-night); border-top: 1px solid var(--hx-accent); }
  .q { flex-shrink: 0; display: flex; align-items: center; gap: 6px; height: 32px; padding-left: 8px; border-bottom: 1px solid var(--hx-border); cursor: text; }
  .q :global(.qi) { color: var(--hx-muted); }
  .txt { flex: 1; min-width: 0; font-size: 12px; white-space: pre; overflow: hidden; display: flex; align-items: center; }
  .caret { display: inline-block; width: 2px; height: 14px; background: var(--hx-accent); margin: 0 1px; animation: blink 1s steps(1) infinite; }
  .ph { color: var(--hx-dim); margin-left: 4px; }
  .x { width: 34px; height: 32px; display: grid; place-items: center; color: var(--hx-muted); border-left: 1px solid var(--hx-border); }
  .list { overflow-y: auto; display: flex; flex-direction: column; }
  .it { display: flex; align-items: center; gap: 6px; min-height: 28px; padding: 0 8px 0 0; text-align: left; border-left: 2px solid transparent; border-bottom: 1px solid var(--hx-bg); }
  .it.on { background: var(--hx-panel); border-left-color: var(--hx-accent); }
  .it :global(.ii) { color: var(--hx-muted); }
  .k { width: 34px; flex-shrink: 0; text-align: center; font-size: 9px; letter-spacing: .04em; color: var(--hx-muted); align-self: stretch; display: grid; place-items: center; background: var(--hx-bg); }
  .k-buffer { color: var(--hx-fg); }
  .lbl { flex: 1; font-size: 12px; }
  .m { color: var(--hx-accent); font-weight: 600; }
  .mod { color: var(--hx-accent); font-size: 11px; }
  .key-h { flex-shrink: 0; font-size: 10px; color: var(--hx-muted); padding: 1px 5px; border: 1px solid var(--hx-border); }
  .none { padding: 10px; color: var(--hx-muted); font-size: 11px; }
</style>
