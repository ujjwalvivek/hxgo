// Images from the phone: pasted or picked, uploaded to the server, then put where they're wanted.
// agent / term: the uploaded file's absolute path, pasted as text (claude and opencode attach an
// image path pasted like that). editor: saved next to the open file and its name typed in
// (![](name) in Markdown).
import { upload } from './api.js'
import { app } from './app.svelte.js'
import { editor } from './editor.svelte.js'
import { term, agentTerm } from './term.svelte.js'

/** A clipboard image gets a usable name (iOS calls them all image.png). */
export function named(file) {
  if (file.name && file.name !== 'image.png') return file
  const ext = (file.type.split('/')[1] || 'png').replace('jpeg', 'jpg')
  const stamp = new Date().toISOString().replace(/[-:T]/g, '').slice(0, 14)
  return new File([file], `pasted-${stamp}.${ext}`, { type: file.type })
}

/** Send files to `where` ('agent' | 'term' | 'editor'). Returns how many went. */
export async function placeImages(files, where) {
  let n = 0
  for (const f of files.map(named)) {
    try {
      if (where === 'editor') {
        const path = editor.view?.doc?.path
        if (!path) { app.say('open a file first: images are saved next to it', 'warn'); return n }
        const dir = path.slice(0, path.lastIndexOf('/'))
        const r = await upload(f, dir)
        const name = r.wire.slice(dir.length + 1)
        if (editor.view?.mode === 'insert') editor.input(editor.view.doc.lang === 'markdown' ? `![](${name})` : name)
        app.say(`saved ${r.wire}`)
      } else {
        const r = await upload(f)
        const t = where === 'term' ? term : agentTerm
        t.term?.paste((n ? ' ' : '') + r.path)
      }
      n++
    } catch (e) { app.say(`image: ${e.message}`, 'error') }
  }
  if (n && where !== 'editor') app.say(n === 1 ? 'image attached' : `${n} images attached`)
  return n
}
