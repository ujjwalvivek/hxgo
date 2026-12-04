// Nerd Font glyphs (bundled JetBrainsMono Nerd Font Mono).
export const I = {
  folder: '', folderOpen: '', file: '', branch: '', git: '', commit: '',
  term: '', agent: '\u{f06a9}', files: '', save: '', search: '', check: '', times: '',
  spin: '', warn: '', err: '', up: '', down: '', refresh: '', pull: '', push: '',
  plus: '', minus: '', eye: '', pencil: '', bolt: '', stop: '', send: '',
  history: '', chev: '', circle: '', diff: '', keyboard: '', lock: '', book: '',
}
const EXT = {
  rs: ['', '#E8A07E'], js: ['', '#E6C77A'], mjs: ['', '#E6C77A'], cjs: ['', '#E6C77A'], ts: ['', '#9CB8D8'], tsx: ['', '#9CB8D8'],
  jsx: ['', '#E6C77A'], py: ['', '#9CB8D8'], md: ['', '#BE728C'], json: ['', '#E6C77A'], html: ['', '#E8A07E'],
  css: ['', '#9CB8D8'], toml: ['', '#BE728C'], yaml: ['', '#BE728C'], yml: ['', '#BE728C'], go: ['', '#8FC9C4'],
  zig: ['', '#E6B47A'], svelte: ['', '#E8A07E'], c: ['', '#9CB8D8'], h: ['', '#B99AD6'], java: ['', '#E8A07E'],
  lock: ['', '#8F6172'], png: ['', '#B99AD6'], jpg: ['', '#B99AD6'], svg: ['', '#E6B47A'], txt: ['', '#BE728C'],
  ps1: ['', '#9CB8D8'], sh: ['', '#9CC4A8'],
}
const NAMES = { dockerfile: ['', '#9CB8D8'], '.gitignore': ['', '#E8A07E'], 'cargo.lock': ['', '#8F6172'], 'package-lock.json': ['', '#8F6172'], license: ['', '#E6C77A'], 'readme.md': ['', '#D392A7'] }
/** [glyph, color] for a file name */
export function fileIcon(name = '') {
  const n = name.toLowerCase()
  if (NAMES[n]) return NAMES[n]
  const ext = n.includes('.') ? n.split('.').pop() : ''
  return EXT[ext] || [I.file, '#BE728C']
}
export const toolIcon = (t) => ({ read: I.eye, edit: I.pencil, write: I.pencil, patch: I.pencil, multiedit: I.pencil, bash: I.term, grep: I.search, glob: I.search, list: I.files, webfetch: I.down, todowrite: I.check, todoread: I.check, task: I.agent })[t] || I.bolt
