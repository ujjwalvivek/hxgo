// A light tick on key taps. Android: navigator.vibrate. iOS Safari has no vibration API;
// since iOS 18 a tap on an <input type=checkbox switch> plays the system haptic, and a
// label.click() from inside a tap counts. So we keep one hidden switch and click it.
// Clicking it must not take focus from the keyboard textarea, so focus is put back.
let label = null
export let hapticsOn = true
export function setHaptics(on) { hapticsOn = !!on }

function ensure() {
  if (label) return label
  label = document.createElement('label')
  label.setAttribute('aria-hidden', 'true')
  label.style.cssText = 'position:fixed;left:-100px;top:0;width:1px;height:1px;overflow:hidden;opacity:0;pointer-events:none'
  const input = document.createElement('input')
  input.type = 'checkbox'
  input.setAttribute('switch', '')
  input.tabIndex = -1
  label.appendChild(input)
  document.body.appendChild(label)
  return label
}

export function tick() {
  if (!hapticsOn) return
  if (navigator.vibrate) { try { navigator.vibrate(8) } catch {} return }
  const active = document.activeElement
  const l = ensure()
  l.click()
  // the click focuses the switch: hand focus back, or drop it so no input is left focused
  const sw = l.firstChild
  if (document.activeElement === sw) {
    if (active && active !== sw && active !== document.body && typeof active.focus === 'function') active.focus({ preventScroll: true })
    else sw.blur()
  }
}

/** one listener for the whole app: any key, tab or pad button ticks */
export function wireHaptics() {
  document.addEventListener('click', (e) => {
    const t = e.target instanceof Element && e.target.closest('.key, .tab, [data-cmd], [data-key], [data-testid=switch-item], [data-testid=completion-item]')
    if (t) tick()
  }, true)
}
