<script>
  import { onMount, tick } from 'svelte'
  import { Terminal } from '@xterm/xterm'
  import { FitAddon } from '@xterm/addon-fit'
  import '@xterm/xterm/css/xterm.css'

  // ---- viewport: app height follows visualViewport so the native keyboard never covers the UI
  let vvh = $state(innerHeight), vvtop = $state(0)
  onMount(() => {
    const vv = window.visualViewport
    const f = () => { vvh = vv.height; vvtop = vv.offsetTop; if (scrollY) scrollTo(0, 0) }
    vv.addEventListener('resize', f); vv.addEventListener('scroll', f); f()
  })

  // ---- state (mirrors the prototype)
  let mode = $state('normal')          // normal | insert
  let sheet = $state(null)             // files | term | agent | null
  let tab = $state('files')
  let level = $state(1)
  let last = $state('tap a key')
  let staged = $state({ 'src/main.rs': true })
  let typed = $state('')               // local-first insert buffer (demo until helix-core lands)

  const src = ['use std::fs;', '', 'fn main() -> anyhow::Result<()> {', '    let path = "notes.txt";', '    let text = fs::read_to_string(path)', '        .map_err(|e| anyhow!("read: {e}"))?;', '    for line in text.lines() {', '        println!("{line}");', '    }', '    Ok(())', '}']
  const diff = { 3: '#E78FAB', 4: '#E78FAB', 5: '#7FBF9A', 6: '#7FBF9A' }
  const picks = ['"read: {e}"', 'anyhow!("read: {e}")', '|e| anyhow!("read: {e}")', '.map_err(|e| anyhow!("read: {e}"))?;']
  const names = ['string', 'macro call', 'closure', 'line', 'statement']
  const grow = () => { level = Math.min(level + 1, 4); last = 'grow → ' + names[level] }
  const shrink = () => { level = Math.max(level - 1, 0); last = 'shrink → ' + names[level] }
  function rows() {
    return src.map((t, i) => {
      let pre = t, sel = '', post = ''
      if (i === 5) { const s = picks[Math.min(level, 3)], at = t.indexOf(s); pre = t.slice(0, at); sel = s; post = t.slice(at + s.length) }
      else if (i === 4 && level === 4) { pre = '    '; sel = t.trim() }
      return { n: i + 1, pre, sel, post, cur: i === 5 || (i === 4 && level === 4), bar: diff[i] }
    })
  }
  const R = $derived(rows())

  const sheets = [['Files', () => open('files')], ['Term', () => open('term')], ['Agent', () => open('agent')], [':w save', () => (last = 'saved')]]
  const note = (l) => () => (last = l)
  const moveKeys = [['b', 'word ◀'], ['k', 'up'], ['w', 'word ▶'], ['h', 'left'], ['j', 'down'], ['l', 'right'], ['⌥i', 'shrink', shrink], ['x', 'line', () => { level = 3; last = 'select line' }], ['⌥o', 'grow', grow], ['gg', 'top'], ['%', 'all'], ['ge', 'end']]
  const actKeys = [['c', 'change', () => { mode = 'insert'; last = 'change selection' }], ['d', 'delete'], ['y', 'yank'], ['p', 'paste'], ['u', 'undo'], ['U', 'redo'], ['/', 'search'], ['n', 'next'], [':', 'command'], ['␣', 'menu'], ['gd', 'goto def'], ['i', 'insert', () => { mode = 'insert'; last = 'insert' }]]
  const accKeys = ['Tab', '◀', '▶', '(', ')', '{', '}', ';', '"']
  const changes = [['src/main.rs', '+6', '−1'], ['Cargo.toml', '+1', '−0']]

  let hidden   // the one hidden 16px textarea
  async function enterInsert() { mode = 'insert'; await tick(); hidden?.focus() }
  function leaveInsert() { mode = 'normal'; hidden?.blur() }
  function open(s) { sheet = s; if (s === 'term') startTerm() }
  function close() { sheet = null; last = 'back to editor' }
  $effect(() => { if (mode === 'insert' && !sheet) hidden?.focus() })

  function onInput(e) { if (e.data) typed += e.data; hidden.value = '' }
  function onKey(e) { if (e.key === 'Backspace') typed = typed.slice(0, -1); if (e.key === 'Enter') typed += '\n' }
  const noFocus = (e) => e.preventDefault()   // taps on pad/key row never steal focus

  // ---- terminal: xterm only draws output; typing goes through our own 16px prompt input
  let termEl, term, fit, pty, cmd = $state(''), ctrl = $state(false), started = false
  const termKeys = ['Esc', 'Ctrl', 'Tab', '↑', '↓', '|', '~', '-', '/']
  const send = (d) => pty?.readyState === 1 && pty.send(JSON.stringify({ i: d }))
  async function startTerm() {
    await tick()
    if (started) return; started = true
    term = new Terminal({ fontSize: 12, fontFamily: "'JetBrains Mono', monospace", theme: { background: '#3A2A30', foreground: '#F7E8EC', cursor: '#F5A3BB' }, convertEol: false, scrollback: 5000 })
    fit = new FitAddon(); term.loadAddon(fit); term.open(termEl); fit.fit(); term.textarea?.setAttribute('readonly', ''); term.textarea?.setAttribute('tabindex', '-1')
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    pty = new WebSocket(`${proto}://${location.host}/pty`)
    pty.onopen = () => sendSize()
    term.onResize(() => sendSize())
    new ResizeObserver(() => fit.fit()).observe(termEl)
    pty.onmessage = (e) => term.write(e.data)
    // ConPTY asks for cursor position before printing; answer it ourselves
    term.onData((d) => send(d))
  }
  const sendSize = () => pty?.readyState === 1 && pty.send(JSON.stringify({ r: [term.cols, term.rows] }))
  function runCmd() { send(cmd + '\r'); cmd = '' }
  function termKey(k) {
    const m = { Esc: '\x1b', Tab: '\t', '↑': '\x1b[A', '↓': '\x1b[B' }
    if (k === 'Ctrl') { ctrl = !ctrl; return }
    if (m[k]) return send(m[k])
    if (ctrl) { send(String.fromCharCode(k.toUpperCase().charCodeAt(0) & 31)); ctrl = false } else cmd += k
  }
</script>

<div class="app" style="height:{vvh}px;top:{vvtop}px">
  <textarea bind:this={hidden} class="hidden" autocapitalize="off" autocorrect="off" spellcheck="false" oninput={onInput} onkeydown={onKey} aria-label="editor input"></textarea>

  <div class="top"><span><span class="dim">notes-cli ›</span> <b class="acc">src/main.rs</b></span><span class="dim">⎇ main ●</span></div>

  <div class="main">
    <div class="code">
      <div class="lines">
        {#each R as l}
          <div class="row" class:cur={l.cur}><span class="bar" style="background:{l.bar ?? 'transparent'}"></span><span class="diag">{l.n === 4 ? '▲' : ''}</span><span class="num" class:curn={l.cur}>{l.n}</span><span class="t">{l.pre}</span><span class="t sel">{l.sel}</span><span class="t">{l.post}</span></div>
        {/each}
        {#if typed}<div class="row"><span class="num">+</span><span class="t">{typed}</span><span class="caret">▌</span></div>{/if}
        <div class="warn">└ warning: `path` could be a &amp;str const</div>
      </div>
      <div class="status"><span class="mode" class:ins={mode === 'insert'}>{mode === 'normal' ? 'NOR' : 'INS'}</span><span style="color:#A2601F">⚠ 1</span><span class="dim">6:22</span><span class="ell">sel: {names[level]} · {last}</span></div>
    </div>

    {#if mode === 'normal'}
      <div class="pad">
        <div class="g4">{#each sheets as [l, f]}<button class="top4" onpointerdown={noFocus} onclick={f}>{l}</button>{/each}</div>
        <div class="two">
          <div class="g3">{#each moveKeys as [k, l, f]}<button class="key" onpointerdown={noFocus} onclick={f ?? note(l)}><span class="k">{k}</span><span class="l">{l}</span></button>{/each}</div>
          <div class="g3">{#each actKeys as [k, l, f]}<button class="key act" onpointerdown={noFocus} onclick={f ? () => { f(); hidden?.focus() } : note(l)}><span class="k">{k}</span><span class="l">{l}</span></button>{/each}</div>
        </div>
      </div>
    {:else}
      <div class="keyrow">
        <button class="esc" onpointerdown={noFocus} onclick={leaveInsert}>Esc</button>
        {#each accKeys as a}<button class="acck" onpointerdown={noFocus} onclick={() => (typed += a.length === 1 ? a : a === 'Tab' ? '  ' : '')}>{a}</button>{/each}
      </div>
    {/if}

    <!-- Files / Git panel -->
    {#if sheet === 'files'}
      <button class="scrim" aria-label="Close panel" onclick={close}></button>
      <div class="panel">
        <div style="display:flex;gap:6px">
          <div class="tabs"><button class:on={tab === 'files'} onclick={() => (tab = 'files')}>Files</button><button class:on={tab === 'git'} onclick={() => (tab = 'git')}>Git · 2</button></div>
          <button class="x" onclick={close} aria-label="Close">✕</button>
        </div>
        {#if tab === 'files'}
          <label class="lbl">Find file or project<input class="inp" placeholder="main"></label>
          <div class="cap">PROJECTS</div>
          <button class="tr">▾ notes-cli</button><button class="tr" style="padding-left:22px">▾ src</button>
          <button class="tr hl"><span>main.rs</span><span>M</span></button>
          <button class="tr" style="padding-left:22px;justify-content:space-between"><span>Cargo.toml</span><span class="acc">M</span></button>
          <button class="tr">▸ weather-bot</button><button class="tr">▸ pomodoro-web</button>
          <button class="newp">+ New project</button>
        {:else}
          <div style="display:flex;justify-content:space-between;align-items:center;padding:4px 2px"><b>⎇ main <span class="dim" style="font-weight:400">↑1 ↓0</span></b><button class="btn">Fetch</button></div>
          <div class="cap">CHANGES</div>
          {#each changes as [p, a, d]}
            <div class="chg"><b class="acc">M</b><span style="flex:1">{p}</span><span style="font-size:11px"><span style="color:#3E8A5F">{a}</span> <span class="acc">{d}</span></span>
              <button class="stg" class:sOn={staged[p]} onclick={() => (staged[p] = !staged[p])} aria-label="Stage">{staged[p] ? '✓' : '+'}</button></div>
          {/each}
          <label class="lbl" style="margin-top:6px">Commit message<input class="inp" value="add --reverse flag"></label>
          <div class="g2"><button class="primary">Commit</button><button class="outline">Push ↑1</button></div>
          <div class="cap" style="margin-top:8px">RECENT</div>
          <div class="rec"><div><span class="mut">a3f9c1</span> read file from arg <span class="mut">· 2h</span></div><div><span class="mut">71be0d</span> init notes-cli <span class="mut">· 1d</span></div></div>
        {/if}
      </div>
    {/if}

    <!-- Terminal -->
    <div class="term" class:shown={sheet === 'term'}>
      <div class="thead"><span>pwsh · notes-cli · shell 1 of 1 ▾</span><button onclick={close}>‹ Editor</button></div>
      <div class="tbody" bind:this={termEl}></div>
      <div class="tkeys">{#each termKeys as t}<button class:on={t === 'Ctrl' && ctrl} onpointerdown={noFocus} onclick={() => termKey(t)}>{t}</button>{/each}</div>
      <div class="tprompt"><input bind:value={cmd} autocapitalize="off" autocorrect="off" spellcheck="false" enterkeyhint="send" placeholder="PS notes-cli>" onkeydown={(e) => e.key === 'Enter' && runCmd()}><button onclick={runCmd} aria-label="Run">↵</button></div>
    </div>

    <!-- Agent (UI shell; opencode proxy comes in phase 3) -->
    {#if sheet === 'agent'}
      <div class="agent">
        <div class="ahead"><button onclick={close}>Editor ›</button><span class="dim" style="font-size:11px">opencode · free model · session 3</span></div>
        <div class="chat">
          <div class="me">add a --reverse flag</div>
          <div class="bot">Edited src/main.rs (+6 −1). Lines print last to first with --reverse.</div>
          <div style="display:flex;gap:6px"><button class="outline" style="padding:0 14px">View diff</button><button class="btn">Open file</button></div>
        </div>
        <div class="aprompt"><input class="inp" style="margin:0;border-color:#B23A62;flex:1" placeholder="Ask the agent" autocapitalize="off"><button class="send" aria-label="Send">↑</button></div>
      </div>
    {/if}
  </div>
</div>

<style>
  :global(html, body) { margin: 0; background: #FBEFF1; overscroll-behavior: none; }
  :global(button) { font-family: inherit; }
  .app { position: fixed; left: 0; width: 100%; display: flex; flex-direction: column; overflow: hidden; background: #FBEFF1; color: #3A2A30; font: 12px 'JetBrains Mono', monospace; }
  .hidden { position: fixed; top: 0; left: 0; width: 1px; height: 1px; font-size: 16px; opacity: 0; border: 0; padding: 0; }
  .dim { color: #7A5F68 } .acc { color: #B23A62 } .mut { color: #9A7F88 } .ell { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .top { height: 34px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; padding: 0 12px; border-bottom: 1px solid #E8C6CE; }
  .main { flex: 1; position: relative; min-height: 0; display: flex; flex-direction: column; }
  .code { flex: 1; position: relative; min-height: 0; overflow: hidden; }
  .lines { padding: 4px 0; line-height: 20px; }
  .row.cur { background: #F7E1E7 } .row { white-space: nowrap }
  .bar { display: inline-block; width: 3px; height: 20px; vertical-align: top; margin-right: 5px }
  .diag { display: inline-block; width: 12px; text-align: center; color: #C77A2E; font-size: 9px }
  .num { display: inline-block; width: 26px; text-align: right; padding-right: 10px; color: #9A7F88 } .curn { color: #B23A62; font-weight: 600 }
  .t { white-space: pre } .sel { background: #F2B3C6; border-radius: 2px } .caret { color: #B23A62 }
  .warn { margin: 2px 0 0 62px; font-size: 10px; line-height: 16px; color: #A2601F }
  .status { position: absolute; left: 0; right: 0; bottom: 0; height: 26px; display: flex; align-items: center; gap: 10px; padding: 0 12px; font-size: 11px; background: #F4DDE2; border-top: 1px solid #E8C6CE }
  .mode { font-weight: 600; padding: 2px 6px; border-radius: 4px; color: #FFF7F8; background: #3A2A30 } .mode.ins { background: #B23A62 }
  .pad { flex-shrink: 0; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; border-radius: 16px 16px 0 0; background: #F4DDE2; border-top: 1px solid #E8C6CE; padding-bottom: max(8px, env(safe-area-inset-bottom)) }
  .g4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 5px } .two { display: flex; gap: 8px } .g3 { flex: 1; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 5px }
  .top4 { height: 38px; border-radius: 9px; font-size: 12px; font-weight: 600; background: #FBEFF1; color: #3A2A30; border: 1px solid #E8C6CE }
  .key { height: 38px; border: 1px solid #E8C6CE; border-radius: 9px; background: #FBEFF1; color: #3A2A30; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px; padding: 0 }
  .key.act { background: #FFF7F8; color: #B23A62 } .k { font-size: 13px; font-weight: 600 } .l { font-size: 9px; color: #7A5F68 }
  .keyrow { flex-shrink: 0; display: flex; gap: 5px; padding: 6px 8px; border-radius: 16px 16px 0 0; overflow-x: auto; background: #F4DDE2; border-top: 1px solid #E8C6CE }
  .esc { height: 38px; min-width: 56px; border: 0; border-radius: 9px; background: #B23A62; color: #FFF7F8; font-size: 13px; font-weight: 600 }
  .acck { height: 38px; min-width: 38px; border: 1px solid #E8C6CE; border-radius: 9px; background: #FBEFF1; color: #3A2A30; font-size: 14px }
  .scrim { position: absolute; inset: 0; border: 0; background: rgba(58,42,48,.22) }
  .panel { border-radius: 0 16px 16px 0; position: absolute; top: 0; bottom: 0; left: 0; width: 88%; animation: inL .22s ease-out; background: #FFF7F8; border-right: 1px solid #E8C6CE; box-shadow: 6px 0 18px rgba(58,42,48,.14); padding: 10px 12px 14px; box-sizing: border-box; display: flex; flex-direction: column; gap: 6px; overflow-y: auto }
  .tabs { flex: 1; display: grid; grid-template-columns: 1fr 1fr; gap: 4px; padding: 3px; border-radius: 11px; background: #F4DDE2 }
  .tabs button { height: 38px; border: 0; border-radius: 9px; font-size: 12px; font-weight: 600; background: transparent; color: #7A5F68 } .tabs button.on { background: #FFF7F8; color: #B23A62; box-shadow: 0 1px 3px rgba(58,42,48,.12) }
  .x { width: 38px; height: 38px; border: 0; border-radius: 9px; background: transparent; color: #7A5F68; font-size: 16px }
  .lbl { font-size: 11px; color: #7A5F68 } .cap { font-size: 10px; color: #7A5F68; letter-spacing: .06em; margin-top: 4px }
  .inp { display: block; width: 100%; box-sizing: border-box; margin: 6px 0 4px; height: 38px; padding: 0 12px; border: 1px solid #E8C6CE; border-radius: 9px; background: #FBEFF1; font: inherit; font-size: 16px; color: #3A2A30 }
  .tr { display: flex; align-items: center; height: 34px; border: 0; background: transparent; font: inherit; color: #3A2A30; text-align: left; flex-shrink: 0 }
  .tr.hl { justify-content: space-between; border-radius: 8px; background: #F7D3DE; padding: 0 10px 0 40px; color: #B23A62; font-weight: 600 }
  .newp { margin-top: auto; height: 38px; border: 1px dashed #B23A62; border-radius: 9px; background: transparent; color: #B23A62; font: inherit; flex-shrink: 0 }
  .btn { height: 38px; padding: 0 12px; border: 1px solid #E8C6CE; border-radius: 9px; background: #FBEFF1; color: #3A2A30; font: inherit }
  .chg { display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 4px 0 10px; border-radius: 8px; background: #FBEFF1; flex-shrink: 0 }
  .stg { width: 38px; height: 38px; border-radius: 9px; font-size: 14px; border: 1px solid #E8C6CE; background: #FFF7F8; color: #B23A62 } .stg.sOn { border: 0; background: #B23A62; color: #FFF7F8 }
  .g2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px }
  .primary { height: 38px; border: 0; border-radius: 9px; background: #B23A62; color: #FFF7F8; font: inherit; font-weight: 600 }
  .outline { height: 38px; border: 1px solid #B23A62; border-radius: 9px; background: transparent; color: #B23A62; font: inherit; font-weight: 600 }
  .rec { display: flex; flex-direction: column; gap: 6px; font-size: 11px; line-height: 16px }
  .term { position: absolute; inset: 0; border-radius: 16px 16px 0 0; overflow: hidden; background: #3A2A30; color: #F7E8EC; display: flex; flex-direction: column; transform: translateY(100%); visibility: hidden; transition: transform .24s ease-out, visibility 0s .24s }
  .term.shown { transform: none; visibility: visible; transition: transform .24s ease-out }
  .thead { height: 34px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; padding: 0 6px 0 14px; color: #CDB3BC; font-size: 11px }
  .thead button { height: 38px; padding: 0 12px; border: 0; background: transparent; color: #F5A3BB; font-size: 12px; font-weight: 600 }
  .tbody { flex: 1; min-height: 0; overflow: hidden; margin: 0 8px 4px; border-radius: 9px; background: #3A2A30; padding: 2px 4px }
  :global(.xterm-viewport) { background: transparent !important; overflow-y: auto !important }
  :global(.xterm) { height: 100% }
  .tkeys { display: flex; gap: 5px; padding: 5px 8px; overflow-x: auto; background: #2E2126; flex-shrink: 0 }
  .tkeys button { height: 38px; min-width: 38px; padding: 0 8px; border: 1px solid #5A4048; border-radius: 9px; background: #4A3840; color: #F7E8EC; font-size: 12px } .tkeys button.on { background: #B23A62 }
  .tprompt { display: flex; gap: 5px; padding: 4px 8px max(8px, env(safe-area-inset-bottom)); background: #2E2126; flex-shrink: 0 }
  .tprompt input { flex: 1; height: 38px; padding: 0 12px; border: 0; border-radius: 9px; background: #4A3840; color: #F7E8EC; font: inherit; font-size: 16px }
  .tprompt button { width: 38px; height: 38px; border: 0; border-radius: 9px; background: #B23A62; color: #FFF7F8; font-size: 16px }
  .agent { border-radius: 16px 0 0 16px; overflow: hidden; position: absolute; inset: 0; animation: inR .22s ease-out; background: #FFF7F8; display: flex; flex-direction: column }
  .ahead { height: 38px; flex-shrink: 0; display: flex; align-items: center; justify-content: space-between; padding: 0 14px 0 6px; border-bottom: 1px solid #E8C6CE }
  .ahead button { height: 38px; padding: 0 12px; border: 0; background: transparent; color: #B23A62; font-size: 12px; font-weight: 600 }
  .chat { flex: 1; min-height: 0; overflow: auto; padding: 12px 14px; display: flex; flex-direction: column; gap: 10px }
  .me { align-self: flex-end; max-width: 85%; background: #F7D3DE; border-radius: 12px; padding: 8px 10px; line-height: 18px } .bot { max-width: 90%; background: #F4DDE2; border-radius: 12px; padding: 8px 10px; line-height: 18px }
  .aprompt { flex-shrink: 0; display: flex; gap: 6px; padding: 8px; border-top: 1px solid #E8C6CE; background: #FBEFF1 }
  .send { width: 38px; height: 38px; border: 0; border-radius: 9px; background: #B23A62; color: #FFF7F8; font-size: 16px }
  @keyframes inL { from { transform: translateX(-100%) } to { transform: none } }
  @keyframes inR { from { transform: translateX(100%) } to { transform: none } }
</style>
