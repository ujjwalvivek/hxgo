// Markdown on the phone: the preview of the current buffer ({"t":"preview"}) and helide's :unwrapmd.
import { readDisk, scratch } from '../lib/env'
import { expect, test } from '../lib/test'

test('preview renders the buffer, unsaved edits included, and never runs raw HTML', async ({ ed }) => {
  const wire = scratch('notes.md', '# Notes\n\n<script>x()</script>\n\nsee [lib](../../alpha/src/lib.rs#L2)\n')
  await ed.open(wire)
  let p = await ed.sendUntil<any>({ t: 'preview' }, (m) => m.t === 'preview')
  expect(p.path).toBe(wire)
  expect(p.html).toContain('<h1>Notes</h1>')
  expect(p.html).toContain('&lt;script&gt;')
  expect(p.html).not.toContain('<script>')
  // beta/t/x.md + ../../alpha/src/lib.rs stays inside the project it starts in
  expect(p.html).toContain('href="hxgo-file:beta/alpha/src/lib.rs#L2"')
  await ed.cmds('goto_file_end', 'open_below')
  await ed.send({ t: 'input', seq: 9001, text: 'unsaved line' })
  await ed.cmd('normal_mode')
  p = await ed.sendUntil<any>({ t: 'preview' }, (m) => m.t === 'preview')
  expect(p.html).toContain('unsaved line')
  expect(readDisk(wire)).not.toContain('unsaved line')
  await ed.command('q!')
})

test(':unwrapmd joins a Markdown file, u undoes it', async ({ ed }) => {
  const wire = scratch('wrap.md', '# T\n\none\ntwo\n\n- a\n- b\n')
  await ed.open(wire)
  const msgs = await ed.commandMsgs('unwrapmd')
  expect(msgs[0].text).toMatch(/^unwrapped/)
  expect(ed.frame.lines.map((l: any) => l.text).slice(0, 3)).toEqual(['# T', '', 'one two'])
  await ed.cmd('undo')
  expect(ed.frame.lines[2].text).toBe('one')
  await ed.command('q!')
})

test(':log-open shows the server log in a scratch buffer', async ({ ed }) => {
  const msgs = await ed.commandMsgs('log-open')
  expect(msgs[0].text).toMatch(/^server log: last \d+ lines/)
  expect(ed.frame.doc.path).toBeNull()
  expect(ed.frame.doc.modified).toBe(false)
  const all = ed.frame.lines.map((l: any) => l.text).join('\n')
  expect(all).toMatch(/INFO/)
  await ed.command('q!')
})
