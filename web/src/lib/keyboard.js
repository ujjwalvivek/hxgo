// The one hidden <textarea> that brings up the iOS keyboard. It never shows text;
// every edit is turned into { text } or { key } and handed to the current sink
// (editor insert mode or the terminal). Handles iOS quirks: beforeinput by inputType,
// composition (IME, dictation), autocorrect replacement, smart punctuation.
const SENTINEL = '  ' // keeps Backspace firing on an "empty" field
const SMART = { '‘': "'", '’': "'", '‚': "'", '“': '"', '”': '"', '„': '"', '—': '--', '–': '-', '…': '...', ' ': ' ' }
export const unsmart = (s) => s.replace(/[‘’‚“”„—–… ]/g, (c) => SMART[c])

let ta = null
let sink = null
let composing = false

function reset() {
  if (!ta) return
  ta.value = SENTINEL
  try { ta.setSelectionRange(SENTINEL.length, SENTINEL.length) } catch {}
}
// a newline arriving as text (WebKit fallback paths) is the Enter key, not a literal \n
const emitText = (s) => { s = unsmart(s); const parts = s.split(/\r?\n/); parts.forEach((p, i) => { if (i) sink?.key('Enter'); if (p) sink?.text(p) }) }

export function attach(el) {
  ta = el
  el.setAttribute('autocomplete', 'off'); el.setAttribute('autocorrect', 'off'); el.setAttribute('autocapitalize', 'none')
  el.setAttribute('spellcheck', 'false'); el.setAttribute('enterkeyhint', 'enter'); el.setAttribute('aria-label', 'keyboard input')
  reset()
  el.addEventListener('beforeinput', (e) => {
    if (composing || e.isComposing) return
    const t = e.inputType
    if (t === 'insertText') { e.preventDefault(); if (e.data) e.data === '\n' ? sink?.key('Enter') : emitText(e.data) }
    else if (t === 'insertLineBreak' || t === 'insertParagraph') { e.preventDefault(); sink?.key('Enter') }
    else if (t === 'deleteContentBackward' || t === 'deleteWordBackward' || t === 'deleteSoftLineBackward') { e.preventDefault(); sink?.key('Backspace') }
    else if (t === 'deleteContentForward') { e.preventDefault(); sink?.key('Delete') }
    else if (t === 'insertReplacementText' || t === 'insertFromPaste' || t === 'insertFromDrop') {
      // autocorrect would replace text we never kept; take the inserted text as typed input only for paste
      e.preventDefault()
      if (t !== 'insertReplacementText') emitText(e.dataTransfer?.getData('text/plain') ?? e.data ?? '')
    }
  })
  // fallback for browsers that don't cancel beforeinput: diff against the sentinel
  el.addEventListener('input', () => {
    if (composing) return
    const v = el.value
    if (v === SENTINEL) return
    if (v.startsWith(SENTINEL)) emitText(v.slice(SENTINEL.length))
    else if (v.length < SENTINEL.length) sink?.key('Backspace')
    reset()
  })
  el.addEventListener('compositionstart', () => { composing = true })
  el.addEventListener('compositionend', (e) => { composing = false; if (e.data) emitText(e.data); reset() })
  el.addEventListener('keydown', (e) => {
    if (composing || e.isComposing) return
    // Enter and Backspace are handled here (and their default prevented) so every browser sends them
    // the same way; beforeinput then doesn't fire for them.
    const map = { Enter: 'Enter', Backspace: 'Backspace', Escape: 'Escape', Tab: 'Tab', ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down', Home: 'Home', End: 'End' }
    const k = map[e.key]
    if (k && !e.metaKey && !e.altKey) { e.preventDefault(); sink?.key(k, e) }
    else if (e.ctrlKey && e.key.length === 1) { e.preventDefault(); sink?.ctrl?.(e.key) }
  })
  el.addEventListener('focus', reset)
}

export function setSink(s) { sink = s }
export function getSink() { return sink }
/** Must be called from inside a tap handler so iOS opens the keyboard. */
export function focusKeyboard(s) { if (s) sink = s; reset(); ta?.focus({ preventScroll: true }) }
export function blurKeyboard() { ta?.blur() }
export const keyboardFocused = () => document.activeElement === ta
/** pointerdown handler for keys that must not steal focus from the textarea */
export const keep = (e) => e.preventDefault()
