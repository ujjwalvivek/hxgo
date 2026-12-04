// The phone's clipboard. iOS only allows clipboard access inside a tap, so both helpers must be
// called from the tap handler itself. A copy may take a promise (text the server sends later):
// Safari accepts a ClipboardItem whose data resolves after the tap.
export function copyText(text) {
  const p = Promise.resolve(text)
  try {
    if (window.ClipboardItem && navigator.clipboard?.write) {
      const blob = p.then((t) => new Blob([t ?? ''], { type: 'text/plain' }))
      return navigator.clipboard.write([new ClipboardItem({ 'text/plain': blob })]).then(() => true, () => fallback(p))
    }
  } catch {}
  return fallback(p)
}
const fallback = (p) => p.then((t) => navigator.clipboard?.writeText(t ?? '')).then(() => true, () => false)

/** Clipboard text, or null when it can't be read (no permission, not in a tap). iOS shows its Paste bubble first. */
export async function pasteText() {
  try { return await navigator.clipboard.readText() } catch { return null }
}
