// Mock hxgo server for working on the UI without the Rust exe:
//   npm run build && npm run mock     -> http://127.0.0.1:8788 (serves dist/)
//   npm run mock & npm run dev        -> vite on :5173 proxying here
// Speaks the PROTOCOL.md shapes with canned data. Not a real editor or shell.
// LAG=600 npm run mock delays editor frames to try local echo.
import http from 'node:http'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { WebSocketServer } from 'ws'

const PORT = Number(process.env.PORT || 8788)
const DIST = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'dist')
const ROOT = 'C:\\Users\\Vivi\\.devlogs'

// ---------------- files / git
const FILES = {
  'notes-cli/Cargo.toml': '[package]\nname = "notes-cli"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\nanyhow = "1"\n',
  'notes-cli/src/main.rs': 'use std::fs;\nuse anyhow::anyhow;\n\nfn main() -> anyhow::Result<()> {\n    let path = "notes.txt";\n    let text = fs::read_to_string(path)\n        .map_err(|e| anyhow!("read: {e}"))?;\n    let reverse = std::env::args().any(|a| a == "--reverse");\n    let mut lines: Vec<&str> = text.lines().collect();\n    if reverse {\n        lines.reverse(); // print last to first, a really long comment so the line has to wrap on a phone screen\n    }\n    for line in lines {\n        println!("{line}");\n    }\n    Ok(())\n}\n',
  'notes-cli/src/store.rs': 'pub struct Store;\n',
  'notes-cli/README.md': '# notes-cli\n',
  'weather-bot/main.py': 'print("hi")\n',
  'pomodoro-web/index.html': '<!doctype html>\n',
}
const GITM = { 'notes-cli/src/main.rs': 'M', 'notes-cli/Cargo.toml': 'M', 'notes-cli/src/store.rs': 'A' }
const projects = [{ name: 'notes-cli', git: true, modified: Date.now() }, { name: 'weather-bot', git: true, modified: Date.now() - 9e6 }, { name: 'pomodoro-web', git: false, modified: Date.now() - 9e7 }]
function tree(project) {
  const rootNode = { name: project, path: project, dir: true, git: null, children: [] }
  for (const p of Object.keys(FILES).filter((f) => f.startsWith(project + '/'))) {
    const parts = p.split('/'); let node = rootNode
    for (let i = 1; i < parts.length; i++) {
      const sub = parts.slice(0, i + 1).join('/'), dir = i < parts.length - 1
      let c = node.children.find((x) => x.path === sub)
      if (!c) { c = { name: parts[i], path: sub, dir, git: dir ? null : GITM[sub] || null, ...(dir ? { children: [] } : {}) }; node.children.push(c) }
      if (GITM[p]) { node.git = node.git || 'M'; if (dir) c.git = 'M' }
      node = c
    }
  }
  const sort = (n) => { n.children?.sort((a, b) => (b.dir - a.dir) || a.name.localeCompare(b.name)); n.children?.forEach(sort) }
  sort(rootNode); return rootNode
}
const git = { branch: 'main', upstream: 'origin/main', ahead: 1, behind: 0,
  files: [{ path: 'src/main.rs', status: 'M', staged: true, unstaged: false, add: 6, del: 1 }, { path: 'Cargo.toml', status: 'M', staged: false, unstaged: true, add: 1, del: 0 }, { path: 'src/store.rs', status: 'A', staged: false, unstaged: true, add: 1, del: 0 }],
  log: [{ hash: 'a3f9c1e', subject: 'read file from arg', when: '2h' }, { hash: '71be0d2', subject: 'init notes-cli', when: '1d' }] }
const DIFF = '--- a/src/main.rs\n+++ b/src/main.rs\n@@ -5,7 +5,12 @@ fn main() -> anyhow::Result<()> {\n     let text = fs::read_to_string(path)\n         .map_err(|e| anyhow!("read: {e}"))?;\n-    for line in text.lines() {\n+    let reverse = std::env::args().any(|a| a == "--reverse");\n+    let mut lines: Vec<&str> = text.lines().collect();\n+    if reverse {\n+        lines.reverse();\n+    }\n+    for line in lines {\n'

// ---------------- editor
const KW = /\b(use|fn|let|mut|if|else|for|in|pub|struct|return|match|impl|as)\b/g
function hl(t) {
  const out = []
  const add = (re, k) => { for (const m of t.matchAll(re)) { const a = m.index, b = a + m[0].length; if (!out.some(([x, y]) => a < y && b > x)) out.push([a, b, k]) } }
  add(/\/\/.*$/g, 'comment'); add(/"(?:[^"\\]|\\.)*"/g, 'string'); add(KW, 'keyword'); add(/\b[A-Z]\w*/g, 'type'); add(/\b\w+!/g, 'macro')
  add(/\b\w+(?=\()/g, 'function'); add(/\b\d+\b/g, 'number'); add(/[{}()[\];,.]/g, 'punctuation'); add(/[=|&<>?:-]+/g, 'operator')
  return out.sort((a, b) => a[0] - b[0])
}
const ed = { path: 'notes-cli/src/main.rs', lines: FILES['notes-cli/src/main.rs'].replace(/\n$/, '').split('\n'), mode: 'normal', cur: { l: 6, c: 30 }, sel: { l: 6, from: 22, to: 31 }, top: 0, rows: 30, rev: 1, modified: false, undo: [], acks: {}, level: 1, msg: '' }
const lvl = ['string', 'macro call', 'closure', 'line', 'statement']
const picks = [[30, 41], [22, 42], [18, 43], [8, 46]]
function frame(client) {
  const lines = []
  for (let n = ed.top; n < Math.min(ed.lines.length, ed.top + ed.rows + 8); n++)
    lines.push({ n, text: ed.lines[n], hl: hl(ed.lines[n]), diff: n >= 7 && n <= 12 ? 'add' : n === 3 ? 'mod' : null, diag: n === 4 ? 'warning' : null })
  const sels = ed.sel ? [{ l: ed.sel.l, from: ed.sel.from, to: ed.sel.to }] : []
  return { t: 'frame', ack: ed.acks[client] || 0, doc: { id: 1, rev: ed.rev, path: ed.path, name: path.basename(ed.path), project: ed.path.split('/')[0], modified: ed.modified, lang: /\.md$/.test(ed.path) ? 'markdown' : /\.toml$/.test(ed.path) ? 'toml' : 'rust', lines: ed.lines.length },
    mode: ed.mode, top: ed.top, lines, sels, cursors: [{ l: ed.cur.l, c: ed.cur.c, primary: true }],
    status: { pos: `${ed.cur.l + 1}:${ed.cur.c + 1}`, sel: ed.sel ? (ed.sel.whole ? 'line' : lvl[ed.level] || '') : '', sels: 1, msg: ed.msg, diags: { e: 0, w: 1 }, search: ed.search ? (() => { const all = mm(); const i = all.findIndex(([l, c]) => l === ed.cur.l && c === ed.cur.c); return { pattern: ed.raw, index: i + 1, total: all.length } })() : null, lsp: ed.path.endsWith('.rs') ? { name: 'rust-analyzer', state: 'ready', detail: '', progress: '' } : { name: 'taplo', state: 'none', detail: 'cargo install taplo-cli --features lsp' } },
    diags: [{ l: 4, from: 8, to: 12, sev: 'warning', msg: '`path` could be a &str const' }] }
}
const clamp = () => { ed.cur.l = Math.max(0, Math.min(ed.lines.length - 1, ed.cur.l)); ed.cur.c = Math.max(0, Math.min(ed.lines[ed.cur.l].length, ed.cur.c)); if (ed.cur.l < ed.top) ed.top = ed.cur.l; if (ed.cur.l >= ed.top + ed.rows) ed.top = ed.cur.l - ed.rows + 1 }
const snap = () => { ed.undo.push(JSON.stringify(ed.lines)); ed.rev++; ed.modified = true }
function cmd(name) {
  const L = ed.lines, c = ed.cur
  ed.msg = ''
  const move = (f) => { f(); ed.sel = null; clamp() }
  const word = (dir) => { const t = L[c.l]; let i = c.c; if (dir > 0) { while (i < t.length && /\w/.test(t[i])) i++; while (i < t.length && !/\w/.test(t[i])) i++ } else { i--; while (i > 0 && !/\w/.test(t[i])) i--; while (i > 0 && /\w/.test(t[i - 1])) i-- } c.c = Math.max(0, i) }
  switch (name) {
    case 'move_char_left': return move(() => c.c--)
    case 'move_char_right': return move(() => c.c++)
    case 'move_line_up': return move(() => c.l--)
    case 'move_line_down': return move(() => c.l++)
    case 'move_next_word_start': return move(() => word(1))
    case 'move_prev_word_start': return move(() => word(-1))
    case 'goto_file_start': return move(() => { c.l = 0; c.c = 0 })
    case 'goto_last_line': return move(() => { c.l = L.length - 1; c.c = 0 })
    case 'extend_line_below': ed.sel = { l: c.l, from: 0, to: L[c.l].length + 1, whole: true }; return
    case 'select_all': ed.sel = null; ed.msg = 'select_all (mock: not drawn)'; return
    case 'expand_selection': case 'shrink_selection': {
      if (c.l !== 6) { ed.msg = 'mock: grow/shrink only on line 7'; return }
      ed.level = Math.max(0, Math.min(3, ed.level + (name === 'expand_selection' ? 1 : -1)))
      const [a, b] = picks[ed.level]; ed.sel = { l: 6, from: a, to: b }; c.c = b - 1; return
    }
    case 'insert_mode': ed.mode = 'insert'; ed.sel = null; return
    case 'append_mode': ed.mode = 'insert'; c.c++; clamp(); ed.sel = null; return
    case 'change_selection': case 'delete_selection': {
      if (ed.sel) { snap(); const t = L[ed.sel.l]; if (ed.sel.whole) { L.splice(ed.sel.l, 1); c.c = 0 } else { L[ed.sel.l] = t.slice(0, ed.sel.from) + t.slice(ed.sel.to); c.c = ed.sel.from } ed.sel = null; clamp() }
      if (name === 'change_selection') ed.mode = 'insert'; return
    }
    case 'open_below': snap(); L.splice(c.l + 1, 0, ''); c.l++; c.c = 0; ed.mode = 'insert'; clamp(); return
    case 'normal_mode': ed.mode = 'normal'; return
    case 'undo': if (ed.undo.length) { ed.lines = JSON.parse(ed.undo.pop()); ed.rev++ } clamp(); return
    default: ed.msg = `mock: ${name}`
  }
}
function key(k) {
  const L = ed.lines, c = ed.cur
  if (k === 'Backspace') { snap(); if (c.c > 0) { L[c.l] = L[c.l].slice(0, c.c - 1) + L[c.l].slice(c.c); c.c-- } else if (c.l > 0) { c.c = L[c.l - 1].length; L[c.l - 1] += L[c.l]; L.splice(c.l, 1); c.l-- } }
  else if (k === 'Enter') { snap(); const t = L[c.l], ind = t.match(/^\s*/)[0]; L.splice(c.l, 1, t.slice(0, c.c), ind + t.slice(c.c)); c.l++; c.c = ind.length }
  else if (k === 'Left') c.c--; else if (k === 'Right') c.c++; else if (k === 'Up') c.l--; else if (k === 'Down') c.l++
  else if (k === 'Tab') { snap(); L[c.l] = L[c.l].slice(0, c.c) + '    ' + L[c.l].slice(c.c); c.c += 4 }
  clamp()
}

// ---------------- pty
const ESC = '\x1b', ST = '\x1b\\'
const osc = (s) => `${ESC}]${s}${ST}`
const prompt = () => osc('133;A') + osc('7;file:///C:/Users/Vivi/.devlogs/notes-cli') + `\x1b[38;5;175mPS notes-cli>\x1b[0m ` + osc('133;B')
const OUT = {
  'cargo run': [0, '\x1b[1;32m   Compiling\x1b[0m notes-cli v0.1.0\r\n\x1b[1;32m    Finished\x1b[0m dev in 0.8s\r\n\x1b[1;32m     Running\x1b[0m `target\\debug\\notes-cli.exe`\r\nhello · world\r\n'],
  'cargo test': [101, '\x1b[1;32m   Compiling\x1b[0m notes-cli v0.1.0\r\n' + Array.from({ length: 9 }, (_, i) => `test tests::case_${i} ... ok\r\n`).join('') +
    'test tests::reverse ... \x1b[31mFAILED\x1b[0m\r\n\r\nfailures:\r\n---- tests::reverse stdout ----\r\nthread \'tests::reverse\' panicked at src/main.rs:13:9:\r\nassertion `left == right` failed\r\n\x1b[31merror\x1b[0m: test failed, to rerun pass `--bin notes-cli`\r\n'],
  'git status': [0, 'On branch main\r\nYour branch is ahead of \'origin/main\' by 1 commit.\r\n\r\nChanges to be committed:\r\n\t\x1b[32mmodified:   src/main.rs\x1b[0m\r\n\r\nChanges not staged for commit:\r\n\t\x1b[31mmodified:   Cargo.toml\x1b[0m\r\n'],
  ls: [0, '\r\n    Directory: C:\\Users\\Vivi\\.devlogs\\notes-cli\r\n\r\nMode  LastWriteTime  Length Name\r\n----  -------------  ------ ----\r\nd---- 12/3/2026      src\r\n-a--- 12/3/2026  120 Cargo.toml\r\n-a--- 12/3/2026   12 README.md\r\n'],
  cls: [0, '\x1b[2J\x1b[H'],
}
let uiState = {}
const mm = () => { const out = []; if (!ed.search) return out; ed.lines.forEach((t, l) => { let i = -1; while ((i = t.indexOf(ed.search, i + 1)) >= 0) out.push([l, i]) }); return out }
const holder = { id: null, by: '', since: 0, socks: new Set() }
const shells = new Map()
function shell(id) {
  if (shells.has(id)) return shells.get(id)
  const s = { id, line: '', log: '', clients: new Set() }
  s.out = (d) => { s.log = (s.log + d).slice(-262144); for (const c of s.clients) c.send(Buffer.from(d, 'utf8'), { binary: true }) }
  s.out('PowerShell 7.5 (hxgo mock)\r\n' + prompt())
  shells.set(id, s)
  return s
}
function ptyInput(s, d) {
  for (const ch of d) {
    if (ch === '\r') {
      const cmd = s.line.trim(); s.line = ''
      s.out('\r\n' + osc('633;E;' + cmd.replace(/\\/g, '\\\\').replace(/;/g, '\\x3b')) + osc('133;C'))
      const [code, out] = OUT[cmd] || (cmd ? [1, `\x1b[31m${cmd.split(' ')[0]}: The term '${cmd.split(' ')[0]}' is not recognized as a name of a cmdlet.\x1b[0m\r\n`] : [0, ''])
      setTimeout(() => s.out(out + osc(`133;D;${code}`) + prompt()), cmd === 'cargo test' ? 900 : cmd ? 250 : 0)
    } else if (ch === '\x7f') { if (s.line) { s.line = s.line.slice(0, -1); s.out('\b \b') } }
    else if (ch === '\x03') { s.line = ''; s.out('^C\r\n' + prompt()) }
    else if (ch >= ' ') { s.line += ch; s.out(ch) }
  }
}

// ---------------- fake opencode TUI (kind=opencode): alt screen, box-drawn input, mouse reporting
const oc = { cols: 80, rows: 24, input: '', msgs: [['assistant', 'opencode (mock) in C:\\Users\\Vivi\\.devlogs. Ask me anything.']], log: '', clients: new Set(), started: false }
oc.out = (d) => { oc.log = (oc.log + d).slice(-262144); for (const c of oc.clients) c.send(Buffer.from(d, 'utf8'), { binary: true }) }
function ocDraw() {
  const W = oc.cols, H = oc.rows, at = (r, c) => `\x1b[${r};${c}H`
  const fit = (t, n) => (t.length > n ? t.slice(0, n - 1) + '…' : t.padEnd(n))
  let o = '\x1b[?1049h\x1b[?1000h\x1b[?1006h\x1b[2J\x1b[H\x1b[48;2;29;9;18m'
  o += at(1, 1) + '\x1b[1;38;2;211;146;167m' + fit(' opencode  \x1b[0;38;2;143;97;114mBuild · claude-sonnet', W + 22) + '\x1b[0m'
  const body = []
  for (const [who, t] of oc.msgs) {
    body.push(who === 'user' ? '\x1b[38;2;211;146;167m▌ \x1b[38;2;241;209;217m' : '\x1b[38;2;156;196;168m▌ \x1b[38;2;217;182;193m')
    const words = t.split(' '); let line = ''
    for (const w of words) { if ((line + w).length > W - 4) { body[body.length - 1] += line; body.push('  '); line = '' } line += w + ' ' }
    body[body.length - 1] += line + '\x1b[0m'; body.push('')
  }
  const top = 3, room = H - 7
  body.slice(-room).forEach((l, i) => (o += at(top + i, 1) + l))
  const bx = H - 4
  o += '\x1b[38;2;114;49;74m' + at(bx, 1) + '┌' + '─'.repeat(W - 2) + '┐' + at(bx + 1, 1) + '│' + at(bx + 1, W) + '│' + at(bx + 2, 1) + '└' + '─'.repeat(W - 2) + '┘'
  o += at(H, 1) + '\x1b[38;2;143;97;114m' + fit(' tab agents  ctrl+p commands  ctrl+x leader  esc interrupt', W) + '\x1b[0m'
  o += at(bx + 1, 3) + '\x1b[38;2;241;209;217m> ' + oc.input.slice(-(W - 7)) + '\x1b[?25h'
  oc.out(o)
}
function ocInput(d) {
  if (d.startsWith('\x1b[<')) return
  for (const ch of d) {
    if (ch === '\r') { if (oc.input.trim()) { oc.msgs.push(['user', oc.input]); const q = oc.input; oc.input = ''; setTimeout(() => { oc.msgs.push(['assistant', `(mock) I would look into "${q}" across the repos in .devlogs and edit files there.`]); ocDraw() }, 400) } }
    else if (ch === '\x7f') oc.input = oc.input.slice(0, -1)
    else if (ch >= ' ') oc.input += ch
  }
  ocDraw()
}

// ---------------- agent (opencode v1 shapes)
const sess = [{ id: 'ses_3', directory: ROOT + '\\notes-cli', title: 'add a --reverse flag', time: { created: Date.now() - 4e6, updated: Date.now() - 1e5 } }]
const now = Date.now()
const amsgs = { ses_3: [
  { info: { id: 'msg_1', sessionID: 'ses_3', role: 'user', time: { created: now - 2e5 } }, parts: [{ id: 'p1', messageID: 'msg_1', sessionID: 'ses_3', type: 'text', text: 'add a --reverse flag' }] },
  { info: { id: 'msg_2', sessionID: 'ses_3', role: 'assistant', time: { created: now - 1.9e5, completed: now - 1.5e5 } }, parts: [
    { id: 'p2', messageID: 'msg_2', sessionID: 'ses_3', type: 'tool', tool: 'read', state: { status: 'completed', input: { filePath: ROOT + '\\notes-cli\\src\\main.rs' }, title: 'src/main.rs', output: '' } },
    { id: 'p3', messageID: 'msg_2', sessionID: 'ses_3', type: 'tool', tool: 'edit', state: { status: 'completed', input: { filePath: ROOT + '\\notes-cli\\src\\main.rs' }, title: 'src/main.rs', output: '' } },
    { id: 'p4', messageID: 'msg_2', sessionID: 'ses_3', type: 'text', text: 'Edited src/main.rs (+6 −1). Lines print last to first with `--reverse`:\n```\ncargo run -- --reverse\n```' }] }] }
const sseClients = new Set()
const emit = (type, properties) => { for (const r of sseClients) r.write(`data: ${JSON.stringify({ type, properties })}\n\n`) }
function agentPrompt(id, text) {
  const u = { id: 'msg_u' + Date.now(), sessionID: id, role: 'user', time: { created: Date.now() } }
  const a = { id: 'msg_a' + Date.now(), sessionID: id, role: 'assistant', time: { created: Date.now() } }
  amsgs[id] ??= []
  amsgs[id].push({ info: u, parts: [{ id: 'pu' + Date.now(), messageID: u.id, sessionID: id, type: 'text', text }] }, { info: a, parts: [] })
  emit('message.updated', { info: u }); emit('message.part.updated', { part: amsgs[id].at(-2).parts[0] })
  emit('session.status', { sessionID: id, status: { type: 'busy' } }); emit('message.updated', { info: a })
  const tool = { id: 'pt' + Date.now(), messageID: a.id, sessionID: id, type: 'tool', tool: 'edit', state: { status: 'running', input: { filePath: ROOT + '\\notes-cli\\src\\main.rs' }, time: { start: Date.now() } } }
  setTimeout(() => emit('message.part.updated', { part: tool }), 400)
  setTimeout(() => { tool.state = { ...tool.state, status: 'completed', title: 'src/main.rs', output: '', metadata: {}, time: { start: 0, end: 1 } }; amsgs[id].at(-1).parts.push(tool); emit('message.part.updated', { part: tool }) }, 1200)
  const reply = { id: 'px' + Date.now(), messageID: a.id, sessionID: id, type: 'text', text: '' }
  const words = 'Added a test `reverse_prints_last_first` in src/main.rs. Run `cargo test` to check it.'.split(' ')
  words.forEach((w, i) => setTimeout(() => { reply.text += (i ? ' ' : '') + w; emit('message.part.updated', { part: { ...reply } }) }, 1400 + i * 60))
  setTimeout(() => { amsgs[id].at(-1).parts.push(reply); emit('session.idle', { sessionID: id }); emit('session.status', { sessionID: id, status: { type: 'idle' } }) }, 1500 + words.length * 60)
}

// ---------------- http
const json = (res, o, code = 200) => { res.writeHead(code, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(o)) }
const body = (req) => new Promise((r) => { let b = ''; req.on('data', (d) => (b += d)); req.on('end', () => { try { r(JSON.parse(b || '{}')) } catch { r({}) } }) })
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2', '.webmanifest': 'application/manifest+json', '.ico': 'image/x-icon' }
const server = http.createServer(async (req, res) => {
  const u = new URL(req.url, 'http://x'), p = u.pathname, q = Object.fromEntries(u.searchParams)
  if ((p.startsWith('/api/') || p.startsWith('/agent/')) && req.headers['x-hxgo'] !== '1') return json(res, { error: 'missing X-Hxgo' }, 403)
  if (p === '/api/projects') return req.method === 'POST' ? (projects.unshift({ name: (await body(req)).name, git: true, modified: Date.now() }), json(res, projects[0])) : json(res, { root: ROOT, projects })
  if (p === '/api/repos') return json(res, { root: ROOT, repos: [{ name: 'notes-cli', branch: 'main', upstream: 'origin/main', ahead: 1, behind: 0, changes: git.files.length, modified: Date.now() }, { name: 'weather-bot', branch: 'dev', upstream: null, ahead: 0, behind: 2, changes: 0, modified: Date.now() - 9e6 }] })
  if (p === '/api/tree') return json(res, tree(q.project))
  if (p === '/api/stats') return json(res, { langs: [{ name: 'Rust', code: 1284 }, { name: 'TOML', code: 31 }, { name: 'Markdown', code: 22 }], files: 9, code: 1337, bytes: 48210, cost: 38211, months: 3.1, people: 1.1, llmCost: 0.92, llmSeconds: 610, llmReviewHours: 0.21 })
  if (p === '/api/git/hunks') {
    const hd = 'diff --git a/src/main.rs b/src/main.rs\n--- a/src/main.rs\n+++ b/src/main.rs\n'
    const h1 = ['@@ -5,7 +5,8 @@ fn main() -> anyhow::Result<()> {', '     let text = fs::read_to_string(path)', '         .map_err(|e| anyhow!("read: {e}"))?;', '-    for line in text.lines() {', '+    let reverse = std::env::args().any(|a| a == "--reverse");', '+    let mut lines: Vec<&str> = text.lines().collect();']
    const h2 = ['@@ -12,3 +13,7 @@', '+    if reverse {', '+        lines.reverse();', '+    }', '+    for line in lines {', '         println!("{line}");']
    const mk = (h) => ({ header: h[0], lines: h.slice(1), patch: hd + h.join('\n') + '\n' })
    return json(res, q.path === 'src/main.rs' ? { unstaged: [mk(h2)], staged: [mk(h1)] } : { unstaged: [], staged: [] })
  }
  if (p === '/api/git/show') {
    if (q.path) return json(res, { diff: DIFF })
    return json(res, { hash: (q.hash + '0'.repeat(40)).slice(0, 40), author: 'ujjwalvivek', when: '2h', subject: 'read file from arg', body: 'The notes file comes from the first argument now,\nfalling back to notes.txt.', files: [{ path: 'src/main.rs', status: 'M', add: 6, del: 1 }, { path: 'README.md', status: 'M', add: 3, del: 0 }] })
  }
  if (p === '/api/grep') {
    const items = []
    for (const [path, text] of Object.entries(FILES)) text.split('\n').forEach((line, i) => { const at = line.indexOf(q.q); if (q.q && at >= 0) items.push({ path, line: i, col: at, text: line, ranges: [[at, at + q.q.length]] }) })
    return json(res, { items: items.slice(0, 50), truncated: false, literal: false })
  }
  if (p === '/api/raw') { const f = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', '..', 'media', 'png', 'hxgo-mark-1024.png'); res.writeHead(200, { 'content-type': 'image/png' }); return res.end(fs.readFileSync(f)) }
  if (p === '/api/find') {
    const s = q.q.toLowerCase(), items = []
    for (const f of [...Object.keys(FILES), ...projects.map((x) => x.name)]) { const idx = []; let j = 0; for (let i = 0; i < f.length && j < s.length; i++) if (f[i].toLowerCase() === s[j]) { idx.push(i); j++ } if (j === s.length) items.push({ path: f, score: 100 - f.length, indices: idx }) }
    return json(res, { items: items.sort((a, b) => b.score - a.score).slice(0, 50) })
  }
  if (p === '/api/git') return q.project === 'notes-cli' ? json(res, git) : json(res, { ...git, files: [], ahead: 0, log: git.log.slice(1) })
  if (p === '/api/git/diff') return json(res, { diff: DIFF })
  if (p === '/api/git/stage' || p === '/api/git/unstage') { const b = await body(req); for (const f of git.files) if (b.paths.includes(f.path)) f.staged = p.endsWith('/stage'); return json(res, { ok: true }) }
  if (p === '/api/git/commit') { const b = await body(req); git.log.unshift({ hash: Math.random().toString(16).slice(2, 9), subject: b.message, when: 'now' }); git.files = git.files.filter((f) => !f.staged); git.ahead++; return json(res, { hash: git.log[0].hash }) }
  if (p.startsWith('/api/git/')) return json(res, { ok: true, output: 'Everything up-to-date' })
  if (p === '/api/buffers') return json(res, { items: [{ id: 1, path: 'notes-cli/src/main.rs', name: 'main.rs', project: 'notes-cli', modified: ed.modified, current: ed.path === 'notes-cli/src/main.rs' }, { id: 2, path: 'notes-cli/Cargo.toml', name: 'Cargo.toml', project: 'notes-cli', modified: false, current: ed.path === 'notes-cli/Cargo.toml' }] })
  if (p === '/api/switch') {
    const b = await body(req), q = (b.q || '').toLowerCase()
    const fz = (f) => { const idx = []; let j = 0; for (let i = 0; i < f.length && j < q.length; i++) if (f[i].toLowerCase() === q[j]) { idx.push(i); j++ } return j === q.length ? idx : null }
    const rank = { buffer: 0, command: 1, repo: 2, file: 3 }, items = []
    for (const x of b.extra || []) { const i = fz(x.label); if (i) items.push({ ...x, indices: i, score: 100 - x.label.length }) }
    for (const r of projects.filter((x) => x.git)) { const i = fz(r.name); if (i) items.push({ kind: 'repo', label: r.name, project: r.name, indices: i, score: 90 }) }
    for (const f of Object.keys(FILES)) { const i = fz(f); if (i) items.push({ kind: 'file', label: f, path: f, project: f.split('/')[0], indices: i, score: 80 - f.length }) }
    items.sort((a, z) => z.score - a.score || rank[a.kind] - rank[z.kind])
    return json(res, { items: items.slice(0, b.limit || 40) })
  }
  if (p === '/api/state') { if (req.method === 'GET') return json(res, uiState); const b = await body(req); if (req.method === 'PUT') uiState = b; else for (const [k, v] of Object.entries(b)) v === null ? delete uiState[k] : (uiState[k] = v); return json(res, { ok: true }) }
  if (p === '/api/shells') return json(res, [...[...shells.values()].map((s) => ({ id: s.id, kind: 'pwsh', project: 'notes-cli', title: 'fish · notes-cli', name: '~/code/notes-cli', alive: true })),
    { id: 'claude', kind: 'claude', title: 'claude', name: 'Add a --reverse flag to notes-cli', alive: true },
    { id: 'claude-2', kind: 'claude', title: 'claude', name: 'Write the release notes', alive: true },
    { id: 'agent', kind: 'opencode', title: 'opencode', name: 'Review src/store.rs', alive: true }])
  if (p === '/api/shells/kill') { shells.delete((await body(req)).id); return json(res, { ok: true }) }
  if (p.startsWith('/api/')) return json(res, { ok: true })
  if (p === '/agent/event') { res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache' }); res.write('data: {"type":"server.connected","properties":{}}\n\n'); sseClients.add(res); req.on('close', () => sseClients.delete(res)); return }
  if (p === '/agent/session') return req.method === 'POST' ? (sess.unshift({ id: 'ses_' + Date.now(), directory: q.directory, title: 'new session', time: { created: Date.now(), updated: Date.now() } }), json(res, sess[0])) : json(res, sess)
  if (p === '/agent/session/status') return json(res, {})
  if (p === '/agent/config/providers') return json(res, { providers: [{ id: 'opencode', name: 'OpenCode Zen', models: { 'grok-code': { name: 'Grok Code Fast (free)' }, 'qwen3-coder': { name: 'Qwen3 Coder (free)' } } }], default: { opencode: 'grok-code' } })
  let m
  if ((m = p.match(/^\/agent\/session\/([^/]+)\/message$/))) return json(res, amsgs[m[1]] || [])
  if ((m = p.match(/^\/agent\/session\/([^/]+)\/prompt_async$/))) { const b = await body(req); agentPrompt(m[1], b.parts?.[0]?.text || ''); res.writeHead(204); return res.end() }
  if (p.startsWith('/agent/')) return json(res, true)
  // static
  let f = path.join(DIST, decodeURIComponent(p))
  if (!f.startsWith(DIST) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) f = path.join(DIST, 'index.html')
  res.writeHead(200, { 'Content-Type': MIME[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(res)
})

const wss = new WebSocketServer({ noServer: true })
server.on('upgrade', (req, sock, head) => {
  const u = new URL(req.url, 'http://x')
  wss.handleUpgrade(req, sock, head, (ws) => {
    // one device at a time (PROTOCOL: busy 4409 / evicted 4410)
    const cid = u.searchParams.get('client') || 'anon', ua = /iPhone/.test(req.headers['user-agent'] || '') ? 'iPhone Safari' : 'Chrome'
    if (holder.id && holder.id !== cid && holder.socks.size) {
      if (u.searchParams.get('takeover') !== '1') { ws.send(JSON.stringify({ t: 'busy', by: holder.by, since: holder.since })); return ws.close(4409, 'busy') }
      for (const o of holder.socks) { try { o.send(JSON.stringify({ t: 'evicted', by: ua })); o.close(4410, 'evicted') } catch {} }
      holder.socks = new Set()
    }
    if (holder.id !== cid) { holder.id = cid; holder.by = ua; holder.since = Date.now() }
    holder.socks.add(ws); ws.on('close', () => holder.socks.delete(ws))
    if (u.pathname === '/ws/edit') {
      let client = 'anon'
      ws.on('message', (d) => {
        const m = JSON.parse(d)
        if (m.t === 'hello') { client = m.client || 'anon'; ed.rows = m.rows || 30 }
        else if (m.t === 'resize') ed.rows = m.rows
        else if (m.t === 'search') { ed.raw = m.pattern; ed.search = m.pattern.replace(/\\(.)/g, '$1'); const all = mm(); if (all.length) { const after = all.findIndex(([l, c]) => l > ed.cur.l || (l === ed.cur.l && c > ed.cur.c)); let i = m.backwards ? (after < 0 ? all.length : after) - 2 : after; i = (i + all.length) % all.length; if (after < 0 && !m.backwards) i = 0; ed.cur = { l: all[i][0], c: all[i][1] }; ed.sel = { l: all[i][0], from: all[i][1], to: all[i][1] + m.pattern.length } } }
        else if (m.t === 'replace') { if (m.seq && m.seq <= (ed.acks[client] || 0)) return; if (m.seq) ed.acks[client] = m.seq; let n = 0; if (m.all) ed.lines = ed.lines.map((t) => t.split(m.pattern).map((x, i, a) => (i < a.length - 1 ? (n++, x + m.with) : x)).join('')); else { const t = ed.lines[ed.cur.l]; const at = t.indexOf(m.pattern, ed.cur.c); if (at >= 0) { ed.lines[ed.cur.l] = t.slice(0, at) + m.with + t.slice(at + m.pattern.length); n = 1 } } ed.modified = ed.modified || n > 0; ws.send(JSON.stringify({ t: 'msg', level: 'info', text: `replaced ${n}` })) }
        else if (m.t === 'cmd' && m.name === 'hover') return ws.send(JSON.stringify({ t: 'hover', text: '```rust\nlet path: &str\n```\nA string slice. The file the notes are read from.' }))
        else if (m.t === 'cmd') cmd(m.name)
        else if (m.t === 'input' || m.t === 'key') {
          if (m.seq <= (ed.acks[client] || 0)) return
          ed.acks[client] = m.seq
          if (m.t === 'input') { snap(); if (ed.mode !== 'insert') ed.mode = 'insert'; const t = ed.lines[ed.cur.l]; ed.lines[ed.cur.l] = t.slice(0, ed.cur.c) + m.text + t.slice(ed.cur.c); ed.cur.c += m.text.length } else key(m.key)
        } else if (m.t === 'tap') { ed.cur = { l: m.line, c: m.col }; ed.sel = null; clamp() }
        else if (m.t === 'scroll') ed.top = Math.max(0, Math.min(ed.lines.length - 1, m.top))
        else if (m.t === 'command') { if (m.line === 'w') { ed.modified = false; ws.send(JSON.stringify({ t: 'msg', level: 'info', text: `saved ${ed.path}` })) } else ws.send(JSON.stringify({ t: 'msg', level: 'warn', text: `mock: :${m.line}` })) }
        else if (m.t === 'complete') { const t = ed.lines[ed.cur.l].slice(0, ed.cur.c); const w = (t.match(/\w*$/) || [''])[0]; const all = [['lines', 'fn(&self) -> Lines', 2], ['len', 'fn(&self) -> usize', 2], ['last', 'fn(self) -> Option', 2], ['let', '', 14], ['loop', '', 14]]; const items = all.filter(([x]) => x.startsWith(w)).map(([label, detail, kind]) => ({ label, detail, kind })); ed.comp = { from: ed.cur.c - w.length, items }; return ws.send(JSON.stringify({ t: 'completion', l: ed.cur.l, from: ed.cur.c - w.length, to: ed.cur.c, items })) }
        else if (m.t === 'complete_accept') { const it = ed.comp?.items[m.index]; if (it) { const t = ed.lines[ed.cur.l]; ed.lines[ed.cur.l] = t.slice(0, ed.comp.from) + it.label + t.slice(ed.cur.c); ed.cur.c = ed.comp.from + it.label.length; ed.modified = true } if (m.seq) ed.acks[client] = Math.max(ed.acks[client] || 0, m.seq) }
        else if (m.t === 'cmd' && m.name === 'hover') return ws.send(JSON.stringify({ t: 'hover', text: '```rust\nlet path: &str\n```\nA string slice. The file the notes are read from.' }))
        else if (m.t === 'switch') { const pth = m.id === 2 ? 'notes-cli/Cargo.toml' : 'notes-cli/src/main.rs'; ed.path = pth; ed.lines = (FILES[pth] || '').replace(/\n$/, '').split('\n'); ed.cur = { l: 0, c: 0 }; ed.top = 0; ed.sel = null; ed.rev++; clamp() }
        else if (m.t === 'open') { ed.path = m.path; ed.lines = (FILES[m.path] || '').replace(/\n$/, '').split('\n'); ed.cur = { l: m.line || 0, c: 0 }; ed.top = 0; ed.sel = null; ed.rev++; clamp() }
        else if (m.t === 'preview') return ws.send(JSON.stringify({ t: 'preview', id: 1, rev: ed.rev, path: ed.path, html: '<h1>notes-cli</h1><p>Prints your notes file, one note per line. A tiny example project for <strong>hxgo</strong>.</p><h2>Usage</h2><pre><code>notes-cli [--reverse] [path]</code></pre><ul><li><code>--reverse</code> prints the newest note first</li><li>the path defaults to <code>notes.txt</code></li></ul><blockquote>See <a href="hxgo-file:notes-cli/src/main.rs">src/main.rs</a> for how it reads the file.</blockquote><table><thead><tr><th>flag</th><th>does</th></tr></thead><tbody><tr><td>--reverse</td><td>newest first</td></tr></tbody></table>' }))
        else if (m.t === 'buffers') return ws.send(JSON.stringify({ t: 'buffers', items: [{ path: ed.path, name: path.basename(ed.path), modified: ed.modified, current: true }, { path: 'notes-cli/Cargo.toml', name: 'Cargo.toml', modified: false, current: false }] }))
        setTimeout(() => ws.readyState === 1 && ws.send(JSON.stringify(frame(client))), Number(process.env.LAG || 60))
      })
    } else if (u.pathname === '/ws/pty' && u.searchParams.get('kind') === 'opencode') {
      oc.clients.add(ws); ws.send(Buffer.from(oc.log, 'utf8'), { binary: true })
      ws.on('message', (d) => { const m = JSON.parse(d); if (m.r) { [oc.cols, oc.rows] = m.r; ocDraw() } if (m.i) ocInput(m.i) })
      ws.on('close', () => oc.clients.delete(ws))
    } else if (u.pathname === '/ws/pty') {
      const s = shell(u.searchParams.get('id') || '1')
      s.clients.add(ws); ws.send(Buffer.from(s.log, 'utf8'), { binary: true })
      ws.on('message', (d) => { const m = JSON.parse(d); if (m.i) ptyInput(s, m.i) })
      ws.on('close', () => s.clients.delete(ws))
    } else if (u.pathname !== '/ws/events') ws.close()
  })
})
server.listen(PORT, '127.0.0.1', () => console.log(`hxgo mock on http://127.0.0.1:${PORT}`))
