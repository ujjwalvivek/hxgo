<script>
  import { api, qs } from '../lib/api.js'
  import { app } from '../lib/app.svelte.js'
  import Icon from './Icon.svelte'
  import { ui } from '../lib/ui.svelte.js'
  const p = $derived(app.gitRepo || app.project)
  let pickRepo = $state(false)
  function openRepos() { pickRepo = !pickRepo; if (pickRepo) app.loadRepos() }
  const g = $derived(app.git[p])
  let msg = $state(ui.commitMsg)
  let busy = $state('')
  let diff = $state(null) // {path, text}
  $effect(() => { ui.commitMsg = msg })
  $effect(() => { if (p) app.loadGit(p) })
  // agent "View diff" lands here
  $effect(() => { const d = app.gitDiff; if (d) { app.gitRepo = d.project; if (d.project === p) { app.gitDiff = null; showDiff(d.path) } } })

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

<button class="rsel" data-testid="git-repo" onclick={openRepos}>
  <span class="rl">repo</span><Icon n="repo" /><span class="ell">{p || 'pick a repo'}</span><Icon n={pickRepo ? 'chevDown' : 'chev'} class="chev" />
</button>
{#if pickRepo}
  <div class="repos">
    {#if !app.repos}<div class="note">finding repos…</div>{/if}
    {#each app.repos || [] as r}
      <button class="ri" class:on={r.name === p} data-testid="git-repo-item" data-name={r.name} onclick={() => { app.gitRepo = r.name; pickRepo = false; diff = null; app.loadGit(r.name) }}>
        <span class="ell">{r.name}</span>
        {#if r.error}<span class="err sm">{r.error}</span>
        {:else}{#if r.changes}<span class="chg-n">+{r.changes}</span>{/if}{#if r.ahead}<span class="sm dim"><Icon n="ahead" size="10px" />{r.ahead}</span>{/if}{#if r.branch}<span class="sm br"><Icon n="branch" size="10px" />{r.branch}</span>{/if}{/if}
      </button>
    {:else}{#if app.repos}<div class="note">no git repos in {app.root}</div>{/if}{/each}
  </div>
{:else if !p}
  <div class="note">open a project first</div>
{:else if !g}
  <div class="note">loading…</div>
{:else if g.nogit}
  <div class="note">{p} is not a git repository</div>
{:else if g.error}
  <div class="note err">{g.error}</div>
{:else}
  <div class="head">
    <Icon n="branch" class="acc" /><span class="ell b" data-testid="git-branch">{g.branch}</span>
    <span class="ab" data-testid="git-ahead" class:hot={g.ahead}><Icon n="ahead" size="11px" />{g.ahead ?? 0}</span>
    <span class="ab" data-testid="git-behind" class:hot={g.behind}><Icon n="behind" size="11px" />{g.behind ?? 0}</span>
    <button data-testid="git-fetch" class="btn sq" disabled={!!busy} onclick={() => run('fetch', '/api/git/fetch')} aria-label="Fetch"><Icon n="refresh" spin={busy === 'fetch'} /></button>
    <button data-testid="git-pull" class="btn" disabled={!!busy} onclick={() => run('pull', '/api/git/pull')}><Icon n={busy === 'pull' ? 'spin' : 'pull'} spin={busy === 'pull'} />pull{g.behind ? ` ${g.behind}` : ''}</button>
  </div>
  <div class="list">
    <div class="rule sec">changes <b>{g.files.length}</b>{#if g.files.some((f) => !f.staged)}<button class="all" onclick={stageAll}>stage all</button>{/if}</div>
    {#each g.files as f}
      <div class="chg" class:staged={f.staged} data-testid="git-file" data-path={f.path}>
        <span class="g-{f.status} st">{f.status}</span>
        <button class="path ell" onclick={() => showDiff(f.path)}>{f.path}</button>
        <span class="n"><span class="add">+{f.add ?? 0}</span> <span class="del">-{f.del ?? 0}</span></span>
        <button data-testid="stage-toggle" aria-pressed={f.staged} class="stg" class:on={f.staged} onclick={() => stage(f)} aria-label={f.staged ? 'Unstage' : 'Stage'}><Icon n={f.staged ? 'check' : 'plus'} /></button>
      </div>
      {#if diff?.path === f.path}
        <pre class="diff">{#each diff.text.split('\n') as l}<span class={lc(l)}>{l}{'\n'}</span>{/each}</pre>
      {/if}
    {:else}<div class="note">clean</div>{/each}

    <label class="cm"><span class="rule">commit message</span>
      <input data-testid="commit-msg" class="inp" bind:value={msg} placeholder="what changed" autocomplete="off" autocorrect="on" enterkeyhint="done"></label>
    <div class="g2">
      <button data-testid="commit" class="btn pri" disabled={!!busy || !g.files.length} onclick={commit}><Icon n={busy === 'commit' ? 'spin' : 'commit'} spin={busy === 'commit'} />commit</button>
      <button data-testid="push" class="btn out" disabled={!!busy} onclick={() => run('push', '/api/git/push')}><Icon n={busy === 'push' ? 'spin' : 'push'} spin={busy === 'push'} />push {g.ahead ?? 0}</button>
    </div>

    <div class="rule sec">history</div>
    <div class="graph">
      {#each g.log || [] as c, i}
        <div class="log" data-testid="git-log-item" class:head={i === 0}><span class="node"></span><span class="hash">{c.hash.slice(0, 7)}</span> {c.subject} <span class="dim">{c.when}</span></div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .rsel { flex-shrink: 0; width: 100%; height: 28px; display: flex; align-items: center; gap: 6px; padding: 0 6px 0 0; margin-top: 2px; background: var(--hx-night); border: 1px solid var(--hx-border); font-weight: 600; text-align: left; }
  .rsel .rl { align-self: stretch; display: grid; place-items: center; padding: 0 6px; font-size: 10px; font-weight: 400; color: var(--hx-muted); border-right: 1px solid var(--hx-border); }
  .rsel .ell { flex: 1; }
  .rsel :global(.chev) { width: 12px; height: 12px; color: var(--hx-dim); }
  .repos { display: flex; flex-direction: column; overflow-y: auto; border: 1px solid var(--hx-border); border-top: 0; background: var(--hx-night); }
  .ri { display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 8px; text-align: left; border-bottom: 1px solid var(--hx-surface); border-left: 2px solid transparent; }
  .ri .ell { flex: 1; } .ri.on { border-left-color: var(--hx-accent); background: var(--hx-panel); font-weight: 600; }
  .sm { font-size: 10px; display: inline-flex; align-items: center; gap: 2px; } .br { color: var(--hx-muted); } .chg-n { font-size: 10px; color: var(--hx-warn); }
  .note { color: var(--hx-muted); padding: 8px 2px; } .err { color: var(--hx-err); }
  .head { display: flex; align-items: center; gap: 6px; flex-shrink: 0; height: 30px; }
  .head :global(.acc) { color: var(--hx-accent); }
  .head .ell { flex: 1; } .b { font-weight: 600; } .sq { width: var(--btn-h); padding: 0; }
  .ab { display: inline-flex; align-items: center; gap: 1px; font-size: 11px; color: var(--hx-dim); } .ab.hot { color: var(--hx-warn); }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
  .sec { padding: 6px 2px 3px; }
  .all { order: 3; margin-left: 6px; color: var(--hx-accent); font-size: 10px; height: 18px; text-transform: none; letter-spacing: 0; }
  .chg { display: flex; align-items: center; gap: 6px; height: 30px; padding-left: 6px; background: var(--hx-night); flex-shrink: 0; border-left: 2px solid var(--hx-border); }
  .chg.staged { border-left-color: var(--hx-add); }
  .st { width: 12px; text-align: center; } .path { flex: 1; text-align: left; height: 100%; }
  .n { font-size: 11px; white-space: nowrap; } .add { color: var(--hx-add); } .del { color: var(--hx-err); }
  .stg { width: 30px; height: 30px; flex-shrink: 0; border-left: 1px solid var(--hx-border); color: var(--hx-muted); display: grid; place-items: center; }
  .stg.on { background: var(--hx-add); color: var(--ink); }
  .diff { margin: 0; padding: 4px 6px; background: var(--hx-night); border-left: 2px solid var(--hx-border); font: inherit; font-size: 10.5px; line-height: 15px; white-space: pre-wrap; word-break: break-all; max-height: 50vh; overflow-y: auto; flex-shrink: 0; }
  .diff .a { color: var(--hx-add); } .diff .d { color: var(--hx-err); } .diff .h { color: var(--hx-muted); }
  .cm { display: flex; flex-direction: column; gap: 3px; margin-top: 6px; flex-shrink: 0; }
  .g2 { display: grid; grid-template-columns: 1fr 1fr; gap: var(--gap); flex-shrink: 0; }
  /* history as a graph: one rail, a square node per commit, the head filled */
  .graph { position: relative; padding-left: 2px; }
  .log { position: relative; padding-left: 16px; font-size: 11px; line-height: 18px; overflow-wrap: anywhere; }
  .log::before { content: ''; position: absolute; left: 4px; top: 0; bottom: 0; width: 1px; background: var(--hx-plum); }
  .log:first-child::before { top: 9px; } .log:last-child::before { bottom: calc(100% - 9px); }
  .node { position: absolute; left: 1px; top: 6px; width: 7px; height: 7px; background: var(--hx-bg); border: 1px solid var(--hx-accent); }
  .log.head .node { background: var(--hx-accent); }
  .hash { color: var(--hx-accent); }
</style>
