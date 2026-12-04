<script>
  import { api, qs } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'

  const p = $derived(app.project)
  const g = $derived(app.git[p])
  let msg = $state(localStorage.getItem('hx.commitmsg') || '')
  let busy = $state('')
  let diff = $state(null) // {path, text}
  $effect(() => localStorage.setItem('hx.commitmsg', msg))
  $effect(() => { if (p) app.loadGit(p) })
  // agent "View diff" lands here
  $effect(() => { const d = app.gitDiff; if (d && d.project === p) { app.gitDiff = null; showDiff(d.path) } })

  async function run(label, path, body) {
    busy = label
    try { const r = await api(path, { project: p, ...body }); if (r?.output) app.say(r.output.trim().split('\n').at(-1) || label); return r }
    catch (e) { app.say(`${label}: ${e.message}`, 'error') }
    finally { busy = ''; app.loadGit(p) }
  }
  const stage = (f) => run(f.staged ? 'unstage' : 'stage', f.staged ? '/api/git/unstage' : '/api/git/stage', { paths: [f.path] })
  const stageAll = () => run('stage', '/api/git/stage', { paths: g.files.filter((f) => !f.staged).map((f) => f.path) })
  async function commit() {
    if (!msg.trim()) return app.say('write a commit message', 'warn')
    if (!g.files.some((f) => f.staged)) await stageAll()
    const r = await run('commit', '/api/git/commit', { message: msg.trim() })
    if (r?.hash) { app.say(`committed ${r.hash.slice(0, 7)}`); msg = '' }
  }
  async function showDiff(path) {
    if (diff?.path === path) { diff = null; return }
    diff = { path, text: '…' }
    try { const r = await api('/api/git/diff?' + qs({ project: p, path })); diff = { path, text: r.diff || '(no diff: file is new or binary)' } }
    catch (e) { diff = { path, text: e.message } }
  }
  const lc = (l) => (l.startsWith('+++') || l.startsWith('---') ? 'h' : l[0] === '+' ? 'a' : l[0] === '-' ? 'd' : l.startsWith('@@') ? 'h' : '')
</script>

{#if !p}
  <div class="note">open a project first</div>
{:else if !g}
  <div class="note">loading…</div>
{:else if g.nogit}
  <div class="note">{p} is not a git repository</div>
{:else if g.error}
  <div class="note err">{g.error}</div>
{:else}
  <div class="head">
    <span class="ell b">{''} <span data-testid="git-branch">{g.branch}</span> <span class="dim n"><span data-testid="git-ahead">↑{g.ahead ?? 0}</span> <span data-testid="git-behind">↓{g.behind ?? 0}</span></span></span>
    <button data-testid="git-fetch" class="btn" disabled={!!busy} onclick={() => run('fetch', '/api/git/fetch')}>{busy === 'fetch' ? '…' : 'Fetch'}</button>
    {#if g.behind}<button class="btn" disabled={!!busy} onclick={() => run('pull', '/api/git/pull')}>{busy === 'pull' ? '…' : `Pull ↓${g.behind}`}</button>{/if}
  </div>
  <div class="list">
    <div class="cap sec"><span>changes · {g.files.length}</span>{#if g.files.some((f) => !f.staged)}<button class="all" onclick={stageAll}>stage all</button>{/if}</div>
    {#each g.files as f}
      <div class="chg" data-testid="git-file" data-path={f.path}>
        <span class="g-{f.status} st">{f.status}</span>
        <button class="path ell" onclick={() => showDiff(f.path)}>{f.path}</button>
        <span class="n"><span class="add">+{f.add ?? 0}</span> <span class="del">−{f.del ?? 0}</span></span>
        <button data-testid="stage-toggle" aria-pressed={f.staged} class="stg" class:on={f.staged} onclick={() => stage(f)} aria-label={f.staged ? 'Unstage' : 'Stage'}>{f.staged ? '✓' : '+'}</button>
      </div>
      {#if diff?.path === f.path}
        <pre class="diff">{#each diff.text.split('\n') as l}<span class={lc(l)}>{l}{'\n'}</span>{/each}</pre>
      {/if}
    {:else}<div class="note">clean</div>{/each}

    <label class="cm"><span class="cap">commit message</span>
      <input data-testid="commit-msg" class="inp" bind:value={msg} placeholder="what changed" autocomplete="off" autocorrect="on" enterkeyhint="done"></label>
    <div class="g2">
      <button data-testid="commit" class="btn pri" disabled={!!busy || !g.files.length} onclick={commit}>{busy === 'commit' ? '…' : 'Commit'}</button>
      <button data-testid="push" class="btn out" disabled={!!busy} onclick={() => run('push', '/api/git/push')}>{busy === 'push' ? '…' : `Push ↑${g.ahead ?? 0}`}</button>
    </div>

    <div class="cap sec">recent</div>
    {#each g.log || [] as c}
      <div class="log" data-testid="git-log-item"><span class="dim">{c.hash.slice(0, 7)}</span> {c.subject} <span class="dim">· {c.when}</span></div>
    {/each}
  </div>
{/if}

<style>
  .note { color: var(--hx-muted); padding: 8px 2px; } .err { color: var(--hx-err); }
  .head { display: flex; align-items: center; gap: var(--gap); flex-shrink: 0; }
  .head .ell { flex: 1; } .b { font-weight: 600; } .n { font-weight: 400; font-size: 11px; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 3px; }
  .sec { display: flex; justify-content: space-between; align-items: center; padding: 6px 0 2px; }
  .all { color: var(--hx-accent); font-size: 10px; text-transform: none; letter-spacing: 0; height: 24px; }
  .chg { display: flex; align-items: center; gap: 6px; height: var(--key-h); padding-left: 8px; background: var(--hx-bg); flex-shrink: 0; }
  .st { width: 12px; } .path { flex: 1; text-align: left; height: 100%; }
  .n { font-size: 11px; white-space: nowrap; } .add { color: var(--hx-add); } .del { color: var(--hx-err); }
  .stg { width: var(--key-h); height: var(--key-h); flex-shrink: 0; border: 1px solid var(--hx-border); color: var(--hx-accent); font-size: 14px; }
  .stg.on { background: var(--hx-accent-dk); border-color: var(--hx-accent-dk); color: var(--hx-fg); }
  .diff { margin: 0; padding: 4px 6px; background: var(--hx-night); font: inherit; font-size: 10.5px; line-height: 15px; white-space: pre-wrap; word-break: break-all; max-height: 50vh; overflow-y: auto; flex-shrink: 0; }
  .diff .a { color: var(--hx-add); } .diff .d { color: var(--hx-err); } .diff .h { color: var(--hx-muted); }
  .cm { display: flex; flex-direction: column; gap: 3px; margin-top: 6px; flex-shrink: 0; }
  .g2 { display: grid; grid-template-columns: 1fr 1fr; gap: var(--gap); flex-shrink: 0; }
  .log { font-size: 11px; line-height: 15px; overflow-wrap: anywhere; }
</style>
