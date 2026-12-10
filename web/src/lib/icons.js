// hxgo icon set: handmade on a 16px grid. 1.5px strokes, square caps, mitred joins,
// squares instead of circles wherever a node or dot is drawn, to sit with the square UI.
// Each entry is the inner SVG markup; <Icon n="name"> wraps it.
const S = (d) => `<path d="${d}"/>`
const F = (d) => `<path d="${d}" fill="currentColor" stroke="none"/>`
const PAGE = 'M3.25 1.75h6.5l3 3v9.5h-9.5z M9.75 1.75v3h3'
export const ICONS = {
  folder: S('M1.75 3.25h4.5l1.5 1.5h6.5v8.5h-12.5z'),
  folderOpen: S('M1.75 13.25v-10h4.5l1.5 1.5h5v2 M1.75 13.25l2-6h10.5l-2 6z'),
  file: S(PAGE),
  code: S(PAGE) + S('M6.5 8.5l-2 2 2 2 M9.5 8.5l2 2-2 2'),
  doc: S(PAGE) + S('M5.5 8.25h5 M5.5 10.5h5 M5.5 12.75h3'),
  conf: S(PAGE) + S('M5.5 8.25h1.5 M8.5 8.25h2 M5.5 10.5h3 M10 10.5h0.5 M5.5 12.75h1.5 M8.5 12.75h2'),
  img: S(PAGE) + S('M4.75 13l2.5-3 1.75 2 1.25-1.25 1.5 2.25'),
  repo: S('M3.25 1.75h9.5v9.5h-9.5z M3.25 11.25v3h3 M9.75 14.25h3v-3') + F('M5.5 4h2v2h-2z'),
  branch: S('M4.75 5.5v5 M11.25 5.5v1c0 2.5-6.5 1.5-6.5 4') + F('M3.25 1.75h3v3h-3z M9.75 1.75h3v3h-3z M3.25 11.25h3v3h-3z'),
  commit: S('M1 8h4 M11 8h4 M5.25 5.25h5.5v5.5h-5.5z'),
  term: S('M1.75 2.75h12.5v10.5h-12.5z M4.5 6l2.25 2-2.25 2 M8.5 10.25h3.25'),
  agent: S('M2.75 5.25h10.5v8h-10.5z M8 2v3.25 M1 8.5v2 M15 8.5v2') + F('M5.25 8h1.75v1.75h-1.75z M9 8h1.75v1.75h-1.75z'),
  save: S('M2.25 2.25h9l2.5 2.5v9h-11.5z M5 2.25v3.5h5.5v-3.5 M5 13.75v-4.5h6v4.5'),
  search: S('M2.25 2.25h7.5v7.5h-7.5z M9.75 9.75l4.25 4.25'),
  check: S('M2.75 8.5l3.25 3.25 7.25-7.5'),
  times: S('M3.5 3.5l9 9 M12.5 3.5l-9 9'),
  spin: S('M8 1.75a6.25 6.25 0 1 1-6.25 6.25'),
  warn: S('M8 1.75l6.5 12.5h-13z M8 6.25v3.5') + F('M7.25 11h1.5v1.5h-1.5z'),
  err: S('M2.25 2.25h11.5v11.5h-11.5z M5.5 5.5l5 5 M10.5 5.5l-5 5'),
  refresh: S('M13.25 8a5.25 5.25 0 1 1-1.6-3.8 M13.25 1.75v3.5h-3.5'),
  pull: S('M8 1.75v8 M4.75 6.5l3.25 3.25 3.25-3.25 M2.25 10.75v3.5h11.5v-3.5'),
  upload: S('M8 10.25v-8 M4.75 5.5l3.25-3.25 3.25 3.25 M2.25 10.75v3.5h11.5v-3.5'),
  push: S('M8 10.25v-8 M4.75 5.5l3.25-3.25 3.25 3.25 M2.25 10.75v3.5h11.5v-3.5'),
  plus: S('M8 2.75v10.5 M2.75 8h10.5'),
  minus: S('M2.75 8h10.5'),
  chev: S('M6 3.5l4.5 4.5-4.5 4.5'),
  chevDown: S('M3.5 6l4.5 4.5 4.5-4.5'),
  up: S('M8 13.5v-11 M3.75 6.75l4.25-4.25 4.25 4.25'),
  down: S('M8 2.5v11 M3.75 9.25l4.25 4.25 4.25-4.25'),
  left: S('M13.5 8h-11 M6.75 3.75l-4.25 4.25 4.25 4.25'),
  right: S('M2.5 8h11 M9.25 3.75l4.25 4.25-4.25 4.25'),
  ret: S('M13.25 2.75v6.5h-10.5 M6 6l-3.25 3.25 3.25 3.25'),
  tab: S('M1.75 8h10 M8.5 4.75l3.25 3.25-3.25 3.25 M14.25 3.5v9'),
  history: S('M2.25 2.25h11.5v11.5h-11.5z M8 4.75v3.5h3'),
  stop: F('M4 4h8v8h-8z'),
  dot: F('M5 5h6v6h-6z'),
  ring: S('M4.25 4.25h7.5v7.5h-7.5z'),
  phone: S('M4.25 1.75h7.5v12.5h-7.5z M7 11.75h2'),
  desktop: S('M1.75 2.25h12.5v8.5h-12.5z M5.5 13.75h5 M8 10.75v3'),
  pencil: S('M2.25 13.75l1-3.75 8-8 2.75 2.75-8 8z M9.5 3.75l2.75 2.75'),
  menu: S('M2 4h12 M2 8h12 M2 12h12'),
  ahead: S('M8 13v-9 M4.5 7.5l3.5-3.5 3.5 3.5'),
  behind: S('M8 3v9 M4.5 8.5l3.5 3.5 3.5-3.5'),
}

const EXT = {
  rs: ['code', 'var(--f-orange)'], js: ['code', 'var(--f-yellow)'], mjs: ['code', 'var(--f-yellow)'], cjs: ['code', 'var(--f-yellow)'], ts: ['code', 'var(--f-blue)'], tsx: ['code', 'var(--f-blue)'],
  jsx: ['code', 'var(--f-yellow)'], py: ['code', 'var(--f-blue)'], go: ['code', 'var(--f-teal)'], zig: ['code', 'var(--f-amber)'], svelte: ['code', 'var(--f-orange)'],
  c: ['code', 'var(--f-blue)'], h: ['code', 'var(--f-purple)'], java: ['code', 'var(--f-orange)'], html: ['code', 'var(--f-orange)'], css: ['code', 'var(--f-blue)'],
  ps1: ['code', 'var(--f-blue)'], sh: ['code', 'var(--f-green)'],
  md: ['doc', 'var(--hx-accent)'], txt: ['doc', 'var(--hx-muted)'],
  json: ['conf', 'var(--f-yellow)'], toml: ['conf', 'var(--hx-muted)'], yaml: ['conf', 'var(--hx-muted)'], yml: ['conf', 'var(--hx-muted)'], lock: ['conf', 'var(--hx-dim)'],
  png: ['img', 'var(--f-purple)'], jpg: ['img', 'var(--f-purple)'], svg: ['img', 'var(--f-amber)'], webp: ['img', 'var(--f-purple)'],
}
const NAMES = { '.gitignore': ['conf', 'var(--f-orange)'], 'cargo.lock': ['conf', 'var(--hx-dim)'], 'package-lock.json': ['conf', 'var(--hx-dim)'], license: ['doc', 'var(--f-yellow)'], dockerfile: ['conf', 'var(--f-blue)'] }
/** [icon name, color] for a file name */
export function fileIcon(name = '') {
  const n = name.toLowerCase()
  if (NAMES[n]) return NAMES[n]
  const ext = n.includes('.') ? n.split('.').pop() : ''
  return EXT[ext] || ['file', 'var(--hx-muted)']
}
