<script>
  import { onMount } from 'svelte'
  import { editor } from './lib/editor.svelte.js'
  import { app } from './lib/app.svelte.js'
  import { term, agentTerm, screen } from './lib/term.svelte.js'
  import { ui } from './lib/ui.svelte.js'
  import { setTheme, TERM } from './lib/theme.js'
  import { tick, wireHaptics, setHaptics } from './lib/haptics.js'
  import { attach, focusKeyboard, blurKeyboard, setSink, getSink, keyboardFocused } from './lib/keyboard.js'
  import TopBar from './components/TopBar.svelte'
  import Code from './components/Code.svelte'
  import Status from './components/Status.svelte'
  import Pad from './components/Pad.svelte'
  import KeyRow from './components/KeyRow.svelte'
  import Menu from './components/Menu.svelte'
  import Switcher, { switchSink } from './components/Switcher.svelte'
  import Panel from './components/Panel.svelte'
  import Terminal from './components/Terminal.svelte'
  import Agent from './components/Agent.svelte'
  import Splash from './components/Splash.svelte'
  import Elsewhere from './components/Elsewhere.svelte'
  import Complete from './components/Complete.svelte'
  import Hover from './components/Hover.svelte'
  import ImageViewer from './components/ImageViewer.svelte'
  import Preview from './components/Preview.svelte'
  import UploadSheet from './components/UploadSheet.svelte'
  import { placeImages } from './lib/images.js'
  import FindBar from './components/FindBar.svelte'

  ui.boot()

  // ---- with the keyboard up the app is exactly the visual viewport, so the keyboard never covers it.
  // With it down the app fills the layout viewport (top:0, bottom:0) and ignores visualViewport:
  // iOS 26 standalone leaves visualViewport ~24px short and offset after the keyboard closes,
  // which pushed the app up under the status bar and left an empty band at the bottom.
  let vh = $state(0), vtop = $state(0)   // vh 0: keyboard down, fill the screen
  onMount(() => {
    const vv = window.visualViewport
    // don't fight iOS while it scrolls a real input (search, commit message) into view:
    // resetting the scroll mid-focus is what made the keyboard open and close again
    const realInput = () => { const a = document.activeElement; return a && a !== ta && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA') }
    const typing = () => { const a = document.activeElement; return !!a && (a.tagName === 'INPUT' || a.tagName === 'TEXTAREA') }
    const f = () => {
      const kb = vv && typing() && innerHeight - vv.height > 120
      if (kb) { vh = Math.round(vv.height); vtop = Math.round(vv.offsetTop) }
      else { vh = 0; vtop = 0 }
      if (screen.kb !== !!kb) { screen.kb = !!kb; if (!kb) { term.refit(); agentTerm.refit() } }
      if ((!kb || scrollY) && !realInput()) scrollTo(0, 0)
    }
    // iOS reports the closed keyboard late; look again once it has settled. The first look waits a
    // microtask: focusout also fires while Svelte removes a focused element, and state can't change
    // in the middle of that teardown (state_unsafe_mutation).
    const later = () => { queueMicrotask(f); setTimeout(f, 80); setTimeout(f, 350) }
    vv?.addEventListener('resize', f); vv?.addEventListener('scroll', f); addEventListener('resize', f)
    addEventListener('focusin', later); addEventListener('focusout', later); f()
    ui.start(); editor.start(); app.start(); wireHaptics()
    // an image pasted anywhere (iOS long-press Paste, a keyboard): the field can't take it, so it
    // goes where the typing goes: the agent, the terminal, or the open file's folder
    document.addEventListener('paste', (e) => {
      const items = [...(e.clipboardData?.items || [])]
      const img = items.find((i) => i.kind === 'file' && i.type.startsWith('image/'))
      if (!img || e.clipboardData.getData('text/plain')) return
      e.preventDefault(); e.stopPropagation()
      const where = app.sheet === 'agent' ? 'agent' : getSink() === term.sink ? 'term' : 'editor'
      placeImages([img.getAsFile()], where)
    }, true)
  })

  let ta = $state()
  $effect(() => { if (ta) attach(ta) })

  const editorSink = {
    text: (s) => editor.input(s),
    key: (k) => (k === 'Escape' ? esc() : editor.key(k)),
    ctrl: (ch) => ch === 'c' && editor.cmd('toggle_comments'),
  }
  setSink(editorSink)

  let prompt = $state(null)   // '/' | ':' | null
  let menu = $state(false)   // false | 'switch' | 'grid'
  const mode = $derived(editor.view?.mode || 'normal')

  // called from a tap, so iOS lets us open the keyboard
  function enterInsert(cmd) { menu = false; focusKeyboard(editorSink); editor.cmd(cmd) }
  function closeMenu() { menu = false; if (getSink() === switchSink) { setSink(editorSink); blurKeyboard() } }
  function esc() { editor.cmd('normal_mode'); blurKeyboard() }
  function openSheet(s) {
    menu = false
    app.open(s)
    if (s === 'term') focusKeyboard(term.sink)
    else if (s === 'agent') { if (agentTerm.focusInput) { blurKeyboard(); agentTerm.focusInput() } else focusKeyboard(agentTerm.sink) }
    else blurKeyboard()
  }

  // keep the keyboard in step with the editor mode and the open sheet
  let lastSheet = null
  $effect(() => {
    const s = app.sheet, m = mode
    if (s !== lastSheet) {
      if (!s && lastSheet) { if (m === 'insert') setSink(editorSink); else blurKeyboard() }
      if (s === 'term') setSink(term.sink)
      else if (s === 'agent') setSink(agentTerm.sink)
      else if (s) { if (getSink() === term.sink || getSink() === agentTerm.sink || m !== 'insert') blurKeyboard() }
      lastSheet = s
    }
    if (!s && m === 'normal' && getSink() === editorSink && keyboardFocused()) blurKeyboard()
    if (!s && getSink() !== switchSink) setSink(editorSink)
  })
  // horizontal swipe on the code switches buffers; vertical moves are left to scrolling
  let sx = 0, sy = 0, st = 0
  function swStart(e) { const t = e.touches[0]; sx = t.clientX; sy = t.clientY; st = Date.now() }
  function swEnd(e) {
    const t = e.changedTouches[0], dx = t.clientX - sx, dy = t.clientY - sy
    if (Date.now() - st < 600 && Math.abs(dx) > 70 && Math.abs(dy) < Math.abs(dx) * 0.4) { tick(); editor.cycleBuffer(dx < 0 ? 1 : -1) }
  }
  $effect(() => setHaptics(ui.haptics))
  $effect(() => agentTerm.useSession(ui.agentId, ui.agent))
  // a link straight to a file: ?file=project/path[:line[:col]] (Harbour, notes, an agent's message).
  // Opened once the editor is connected, then dropped from the address so a reload doesn't repeat it.
  let deep = (() => {
    const f = new URLSearchParams(location.search).get('file')
    const m = f && /^(.+?)(?::(\d+))?(?::(\d+))?$/.exec(f.trim())
    return m ? { path: m[1].replace(/^\/+/, ''), line: m[2] ? Number(m[2]) - 1 : undefined, col: m[3] ? Number(m[3]) : undefined } : null
  })()
  $effect(() => {
    if (!deep || !editor.view) return
    const d = deep; deep = null
    app.openFile(d.path, d.line, d.col)
    const u = new URL(location.href); u.searchParams.delete('file'); history.replaceState(null, '', u)
  })
  $effect(() => { const t = setTheme(ui.theme); for (const x of [term, agentTerm]) if (x.term) x.term.options.theme = TERM[t] })
  function codeTap() { if (mode === 'insert' && !app.sheet && !keyboardFocused()) focusKeyboard(editorSink) }

  let toastShown = $state(null)
  $effect(() => { const t = app.toast; if (!t) return; toastShown = t; const id = setTimeout(() => toastShown === t && (toastShown = null), 3500); return () => clearTimeout(id) })
</script>

<Elsewhere />
<div class="app" data-mode={mode} style={vh ? `bottom:auto;height:${vh}px;transform:translateY(${vtop}px)` : ''}>
  <textarea bind:this={ta} class="kb" data-testid="input"></textarea>
  <TopBar />
  <div class="main">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="ed" onclick={codeTap} ontouchstart={swStart} ontouchend={swEnd}><Code onTap={codeTap} /><Splash /><Hover /></div>
    <Status bind:prompt />
    {#if prompt}
      <!-- the prompt input owns the keyboard -->
    {:else if menu === 'find'}
      <FindBar onClose={() => (menu = false)} />
    {:else if menu === 'switch'}
      <Switcher onClose={closeMenu} onInsert={enterInsert} onGrid={() => { blurKeyboard(); menu = 'grid' }} onFind={() => (menu = 'find')} onSheet={openSheet} />
    {:else if menu}
      <Menu onClose={closeMenu} onInsert={enterInsert} />
    {:else if mode === 'insert'}
      <Complete />
      <KeyRow onEsc={esc} />
    {:else}
      <Pad onInsert={enterInsert} onPrompt={(p) => { blurKeyboard(); prompt = p }} onMenu={() => { menu = 'switch'; focusKeyboard(switchSink) }} onSheet={openSheet} />
    {/if}

    {#if app.sheet === 'files'}<Panel />{/if}
    <Terminal shown={app.sheet === 'term'} />
    <Agent shown={app.sheet === 'agent'} />
    <ImageViewer />
    <Preview />
    <UploadSheet />
    {#if toastShown}<button class="toast {toastShown.level}" onclick={() => (toastShown = null)}>{toastShown.text}</button>{/if}
  </div>
  <!-- the same band under every view: room for the home-indicator swipe, so keys never sit on the
       screen edge where iOS swallows the first tap. Hidden while the keyboard is up. -->
  {#if !vh}<footer class="foot" data-testid="foot" aria-hidden="true"><img src="/wordmark/{ui.theme}.svg" alt="" height="12"></footer>{/if}
</div>

<style>
  .app { position: fixed; top: 0; bottom: 0; left: 0; width: 100%; display: flex; flex-direction: column; overflow: hidden; background: var(--hx-bg);
    padding-top: env(safe-area-inset-top); padding-left: env(safe-area-inset-left); padding-right: env(safe-area-inset-right); }
  .kb { position: fixed; top: 0; left: 0; width: 2px; height: 2px; font-size: 16px; opacity: 0; border: 0; padding: 0; margin: 0; resize: none; caret-color: transparent; color: transparent; background: transparent; z-index: -1; }
  .foot { flex-shrink: 0; height: max(26px, env(safe-area-inset-bottom)); display: flex; align-items: center; justify-content: center; background: var(--hx-night);
    border-top: 1px solid var(--hx-border); pointer-events: none; }
  .foot img { height: 12px; width: auto; opacity: .55; }
  .main { flex: 1; min-height: 0; display: flex; flex-direction: column; position: relative; }
  .ed { flex: 1; min-height: 0; display: flex; flex-direction: column; cursor: pointer; position: relative; }
  .toast { position: absolute; left: 8px; right: 8px; top: 6px; z-index: 20; padding: 8px 10px; text-align: left; background: var(--hx-night); border: 1px solid var(--hx-border); border-left: 3px solid var(--hx-accent);
    overflow-wrap: anywhere; white-space: pre-wrap; max-height: 40%; overflow: hidden; }
  .toast.error { border-left-color: var(--hx-err); color: var(--hx-err); } .toast.warn { border-left-color: var(--hx-warn); }
</style>
