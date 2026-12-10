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
  // amend: fold staged changes (and a new message, if typed) into the last commit
  let amend = $state(false)
  async function commit() {
    if (!amend && !msg.trim()) return app.say('write a commit message', 'warn')
    if (!amend && !g.files.some((f) => f.staged)) await stageAll()
    const r = await run(amend ? 'amend' : 'commit', '/api/git/commit', { message: msg.trim(), amend })
    if (r?.hash) { app.say(`${amend ? 'amended' : 'committed'} ${r.hash.slice(0, 7)}`); msg = ''; amend = false }
  }
  async function undoLast() {
    const r = await run('undo', '/api/git/undo', {})
    if (r?.ok) { cm = null; if (!msg.trim()) msg = r.subject; app.say('last commit undone: its changes are staged') }
  }
  // a file's changes as hunks, staged and not, each staged or unstaged on its own (like helide's
  // git panel); a new or binary file has no hunks and shows its whole diff instead
  async function loadDiff(path) {
    const [d, h] = await Promise.all([api('/api/git/diff?' + qs({ project: p, path })), api('/api/git/hunks?' + qs({ project: p, path })).catch(() => null)])
    return { path, text: d.diff || '(no diff: file is new or binary)', staged: h?.staged || [], unstaged: h?.unstaged || [] }
  }
  async function showDiff(path) {
    if (diff?.path === path) { diff = null; return }
    diff = { path, text: '…', staged: [], unstaged: [] }
    try { diff = await loadDiff(path) } catch (e) { diff = { path, text: e.message, staged: [], unstaged: [] } }
  }
  async function hunk(h, action) {
    const path = diff?.path
    const r = await run(action, '/api/git/hunk', { patch: h.patch, action })
    if (r?.ok && path) { try { diff = await loadDiff(path) } catch {} }
  }

  // branches: tap the branch name for the list, switch with a tap, or make a new one from here
  let pickBranch = $state(false), branches = $state(null), newBranch = $state('')
  async function openBranches() {
    pickBranch = !pickBranch
    if (!pickBranch) return
    branches = null
    try { branches = await api('/api/git/branches?' + qs({ project: p })) } catch (e) { branches = { error: e.message } }
  }
  async function switchTo(name, create = false) {
    const r = await run(create ? 'new branch' : 'switch', '/api/git/checkout', { branch: name, create })
    if (r?.ok) { pickBranch = false; newBranch = ''; diff = null; app.say(create ? `on new branch ${name}` : `switched to ${name}`) }
  }
  const stashPush = () => run('stash', '/api/git/stash', { action: 'push', message: msg.trim() || undefined }).then((r) => r?.ok && (diff = null, app.say('changes stashed')))
  const stashPop = () => run('pop', '/api/git/stash', { action: 'pop' }).then((r) => r?.ok && app.say('stash applied'))
  // discard is two taps: the first arms it for a few seconds, the second does it (a copy of the
  // file goes to .hxgo-trash/ on the server either way)
  let armed = $state('')
  let armT = 0
  async function discard(f) {
    if (armed !== f.path) { armed = f.path; clearTimeout(armT); armT = setTimeout(() => (armed = ''), 4000); return }
    armed = ''; diff = null
    const r = await run('discard', '/api/git/discard', { paths: [f.path] })
    if (r?.ok) app.say(`discarded ${f.path} (a copy is in .hxgo-trash)`)
  }
  // a commit from the history: its message, author and files; a file's diff in it on a tap
  let cm = $state(null)     // {hash, …/api/git/show reply} or {hash, error}
  let commitDiff = $state(null) // {path, text}
  async function showCommit(hash) {
    if (cm?.hash?.startsWith(hash) || cm?.short === hash) { cm = null; commitDiff = null; return }
    cm = { short: hash, loading: true }; commitDiff = null
    try { cm = { short: hash, ...(await api('/api/git/show?' + qs({ project: p, hash }))) } } catch (e) { cm = { short: hash, error: e.message } }
  }
  async function showCommitFile(path) {
    if (commitDiff?.path === path) { commitDiff = null; return }
    commitDiff = { path, text: '…' }
    try { const r = await api('/api/git/show?' + qs({ project: p, hash: cm.hash, path })); commitDiff = { path, text: r.diff || '(no diff: binary)' } }
    catch (e) { commitDiff = { path, text: e.message } }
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
    <button class="bsel ell" data-testid="git-branch-pick" onclick={openBranches}><Icon n="branch" class="acc" /><span class="ell b" data-testid="git-branch">{g.branch}</span><Icon n={pickBranch ? 'chevDown' : 'chev'} class="chev" /></button>
    <span class="ab" data-testid="git-ahead" class:hot={g.ahead}><Icon n="ahead" size="11px" />{g.ahead ?? 0}</span>
    <span class="ab" data-testid="git-behind" class:hot={g.behind}><Icon n="behind" size="11px" />{g.behind ?? 0}</span>
    <button data-testid="git-fetch" class="btn sq" disabled={!!busy} onclick={() => run('fetch', '/api/git/fetch')} aria-label="Fetch"><Icon n="refresh" spin={busy === 'fetch'} /></button>
    <button data-testid="git-pull" class="btn" disabled={!!busy} onclick={() => run('pull', '/api/git/pull')}><Icon n={busy === 'pull' ? 'spin' : 'pull'} spin={busy === 'pull'} />pull{g.behind ? ` ${g.behind}` : ''}</button>
  </div>
  {#if pickBranch}
    <div class="repos" data-testid="git-branches">
      {#if !branches}<div class="note">loading branches…</div>
      {:else if branches.error}<div class="note err">{branches.error}</div>
      {:else}
        {#each branches.local as b}
          <button class="ri" class:on={b.current} data-testid="git-branch-item" data-name={b.name} disabled={b.current || !!busy} onclick={() => switchTo(b.name)}><span class="ell">{b.name}</span><span class="sm dim">{b.when}</span></button>
        {/each}
        {#each branches.remote as b}
          <button class="ri" data-testid="git-branch-item" data-name={b.name} disabled={!!busy} onclick={() => switchTo(b.name)}><span class="ell dim">{b.name}</span><span class="sm dim">{b.when}</span></button>
        {/each}
        <form class="nb" onsubmit={(e) => { e.preventDefault(); if (newBranch.trim()) switchTo(newBranch.trim(), true) }}>
          <input data-testid="git-new-branch" class="inp" bind:value={newBranch} placeholder="new branch from here" autocomplete="off" autocapitalize="none" autocorrect="off" spellcheck="false" enterkeyhint="go">
          <button class="btn" disabled={!newBranch.trim() || !!busy}><Icon n="plus" />create</button>
        </form>
      {/if}
    </div>
  {/if}
  <div class="list">
    {#if g.stashes?.length}
      <div class="stash" data-testid="git-stash-row"><span class="ell"><span class="dim">stashed</span> {g.stashes[0].subject}{#if g.stashes.length > 1} <span class="dim">+{g.stashes.length - 1}</span>{/if}</span><button class="btn" data-testid="git-stash-pop" disabled={!!busy} onclick={stashPop}>pop</button></div>
    {/if}
    <div class="rule sec">changes <b>{g.files.length}</b>{#if g.files.some((f) => !f.staged)}<button class="all" onclick={stageAll}>stage all</button>{/if}{#if g.files.length}<button class="all" data-testid="git-stash" disabled={!!busy} onclick={stashPush}>stash</button>{/if}</div>
    {#each g.files as f}
      <div class="chg" class:staged={f.staged} data-testid="git-file" data-path={f.path}>
        <span class="g-{f.status} st">{f.status}</span>
        <button class="path ell" onclick={() => showDiff(f.path)}>{f.path}</button>
        <span class="n"><span class="add">+{f.add ?? 0}</span> <span class="del">-{f.del ?? 0}</span></span>
        <button data-testid="stage-toggle" aria-pressed={f.staged} class="stg" class:on={f.staged} onclick={() => stage(f)} aria-label={f.staged ? 'Unstage' : 'Stage'}><Icon n={f.staged ? 'check' : 'plus'} /></button>
      </div>
      {#if diff?.path === f.path}
        {#if diff.staged.length || diff.unstaged.length}
          {#each [['unstaged', diff.unstaged, 'stage'], ['staged', diff.staged, 'unstage']] as [kind, list, action]}
            {#each list as h}
              <div class="hk" class:st2={kind === 'staged'} data-testid="git-hunk" data-kind={kind}>
                <div class="hh"><span class="ell">{h.header}</span><button data-testid="git-hunk-{action}" disabled={!!busy} onclick={() => hunk(h, action)}>{action}</button></div>
                <pre class="diff">{#each h.lines as l}<span class={lc(l)}>{l}{'\n'}</span>{/each}</pre>
              </div>
            {/each}
          {/each}
        {:else}
          <pre class="diff">{#each diff.text.split('\n') as l}<span class={lc(l)}>{l}{'\n'}</span>{/each}</pre>
        {/if}
        <div class="acts"><button data-testid="git-discard" class="btn" class:warn={armed === f.path} disabled={!!busy} onclick={() => discard(f)}><Icon n="times" />{armed === f.path ? 'tap again to discard' : 'discard changes'}</button></div>
      {/if}
    {:else}<div class="note">clean</div>{/each}

    <label class="cm"><span class="rule">commit message<button type="button" class="am" class:on={amend} data-testid="git-amend" onclick={() => (amend = !amend)} aria-pressed={amend}>amend last</button></span>
      <input data-testid="commit-msg" class="inp" bind:value={msg} placeholder="what changed" autocomplete="off" autocorrect="on" enterkeyhint="done"></label>
    <div class="g2">
      <button data-testid="commit" class="btn pri" disabled={!!busy || (!g.files.length && !amend)} onclick={commit}><Icon n={busy === 'commit' || busy === 'amend' ? 'spin' : 'commit'} spin={busy === 'commit' || busy === 'amend'} />{amend ? 'amend' : 'commit'}</button>
      <button data-testid="push" class="btn out" disabled={!!busy} onclick={() => run('push', '/api/git/push')}><Icon n={busy === 'push' ? 'spin' : 'push'} spin={busy === 'push'} />push {g.ahead ?? 0}</button>
    </div>

    <div class="rule sec">history</div>
    <div class="graph">
      {#each g.log || [] as c, i}
        <!-- a div, not a button: iOS doesn't let a button grow with wrapped text -->
        <div class="log" role="button" tabindex="0" data-testid="git-log-item" data-hash={c.hash} class:head={i === 0} class:open={cm?.short === c.hash} onclick={() => showCommit(c.hash)} onkeydown={(e) => e.key === 'Enter' && showCommit(c.hash)}><span class="node"></span><span class="hash">{c.hash.slice(0, 7)}</span> {c.subject} <span class="dim">{c.when}</span></div>
        {#if cm?.short === c.hash}
          <div class="cd" data-testid="git-commit">
            {#if cm.loading}<div class="dim">loading…</div>
            {:else if cm.error}<div class="err">{cm.error}</div>
            {:else}
              <div class="dim ca">{cm.author} · {cm.when} · {cm.hash.slice(0, 12)}</div>
              {#if cm.body}<pre class="cb">{cm.body}</pre>{/if}
              {#each cm.files as f}
                <button class="cf" data-testid="git-commit-file" onclick={() => showCommitFile(f.path)}><span class="g-{f.status} st">{f.status}</span><span class="ell">{f.path}</span><span class="n"><span class="add">+{f.add ?? '·'}</span> <span class="del">-{f.del ?? '·'}</span></span></button>
                {#if commitDiff?.path === f.path}<pre class="diff">{#each commitDiff.text.split('\n') as l}<span class={lc(l)}>{l}{'\n'}</span>{/each}</pre>{/if}
              {/each}
              {#if i === 0 && (g.ahead > 0 || !g.upstream)}<div class="acts"><button class="btn" data-testid="git-undo" disabled={!!busy} onclick={undoLast}>undo this commit (keeps its changes)</button></div>{/if}
            {/if}
          </div>
        {/if}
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
  .graph { position: relative; padding-left: 2px; flex-shrink: 0; }
  .log { position: relative; padding-left: 16px; font-size: 11px; line-height: 18px; overflow-wrap: anywhere; }
  .log::before { content: ''; position: absolute; left: 4px; top: 0; bottom: 0; width: 1px; background: var(--hx-plum); }
  .log:first-child::before { top: 12px; } .log:last-child::before { bottom: calc(100% - 12px); }
  .node { position: absolute; left: 1px; top: 9px; width: 7px; height: 7px; background: var(--hx-bg); border: 1px solid var(--hx-accent); }
  .log.head .node { background: var(--hx-accent); }
  .hash { color: var(--hx-accent); }
  .log { cursor: pointer; padding-top: 3px; padding-bottom: 3px; }
  .log:active { background: var(--hx-plum); }
  .log.open { background: var(--hx-panel); font-weight: 600; }
  /* the details sit under the commit's text, on the same rail */
  .cd { position: relative; margin: 0 0 6px; padding: 2px 6px 4px 16px; background: var(--hx-panel); display: flex; flex-direction: column; gap: 2px; font-size: 11px; }
  .cd::before { content: ''; position: absolute; left: 4px; top: 0; bottom: 0; width: 1px; background: var(--hx-plum); }
  .am { margin-left: 8px; height: 18px; padding: 0 6px; font-size: 10px; border: 1px solid var(--hx-border); color: var(--hx-muted); text-transform: none; letter-spacing: 0; }
  .am.on { border-color: var(--hx-accent); color: var(--hx-accent); font-weight: 600; }
  .cb { margin: 0; font: inherit; white-space: pre-wrap; color: var(--hx-out); overflow-wrap: anywhere; }
  .ca { font-size: 10px; }
  .cf { display: flex; align-items: center; gap: 6px; min-height: 24px; text-align: left; width: 100%; }
  .cf .ell { flex: 1; min-width: 0; }
  .bsel { flex: 1; min-width: 0; height: 30px; display: flex; align-items: center; gap: 6px; text-align: left; }
  .bsel :global(.chev) { width: 12px; height: 12px; color: var(--hx-dim); flex-shrink: 0; }
  .ri:disabled { opacity: 1; }
  .nb { display: flex; gap: var(--gap); padding: 4px; }
  .nb .inp { flex: 1; height: 28px; }
  .stash { display: flex; align-items: center; gap: 6px; padding: 2px 0 2px 8px; border-left: 2px solid var(--hx-warn); background: var(--hx-night); flex-shrink: 0; font-size: 11px; }
  .stash .btn { height: 26px; }
  .hk { flex-shrink: 0; border-left: 2px solid var(--hx-border); background: var(--hx-night); margin-bottom: 2px; }
  .hk.st2 { border-left-color: var(--hx-add); }
  .hh { display: flex; align-items: center; gap: 6px; padding-left: 6px; font-size: 10px; color: var(--hx-muted); border-bottom: 1px solid var(--hx-surface); }
  .hh button { height: 24px; padding: 0 10px; color: var(--hx-accent); font-weight: 600; border-left: 1px solid var(--hx-border); }
  .hk .diff { border-left: 0; max-height: none; }
  .acts { display: flex; justify-content: flex-end; padding: 2px 0 6px; flex-shrink: 0; }
  .acts .btn { height: 26px; font-size: 11px; color: var(--hx-muted); }
  .acts .btn.warn { border-color: var(--hx-err); color: var(--hx-err); font-weight: 600; }
</style>
