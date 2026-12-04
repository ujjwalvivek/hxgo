<script>
  // Agent screen (from the right): a thin opencode client. Prompt sits above the keyboard.
  import { agent } from '../lib/agent.svelte.js'
  import { app } from '../lib/app.svelte.js'
  import { I, toolIcon as tIcon } from '../lib/icons.js'
  let input = $state(''), chat = $state(), inp = $state()
  let menu = $state(false)
  let openReason = $state(new Set())

  $effect(() => { agent.start() })
  $effect(() => { agent.msgs; if (chat) queueMicrotask(() => (chat.scrollTop = chat.scrollHeight)) })

  const session = $derived(agent.sessions.find((s) => s.id === agent.sid))
  const sIdx = $derived(agent.sessions.length - agent.sessions.findIndex((s) => s.id === agent.sid))
  const modelName = $derived(agent.model ? agent.model.modelID : 'default model')
  const busy = $derived(agent.status !== 'idle')

  function send() { const t = input; input = ''; agent.send(t) }
  // "C:\Users\me\projects\notes-cli\src\main.rs" -> "notes-cli/src/main.rs"
  function wire(fp) {
    if (!fp) return null
    const f = fp.replace(/\\/g, '/'), r = (app.root || '').replace(/\\/g, '/').replace(/\/$/, '')
    if (r && f.toLowerCase().startsWith(r.toLowerCase() + '/')) return f.slice(r.length + 1)
    if (!/^([A-Za-z]:)?\//.test(f) && app.project) return `${app.project}/${f}`
    return null
  }
  function blocks(text) {
    const out = [], re = /```[^\n]*\n([\s\S]*?)(```|$)/g
    let i = 0, m
    while ((m = re.exec(text))) { if (m.index > i) out.push({ t: text.slice(i, m.index) }); out.push({ code: m[1] }); i = re.lastIndex }
    if (i < text.length) out.push({ t: text.slice(i) })
    return out
  }
  const toolLabel = (p) => {
    const i = p.state?.input || {}
    const w = wire(i.filePath || i.path)
    return p.state?.title || (w ? w.split('/').slice(1).join('/') : '') || i.command || i.pattern || i.description || ''
  }
  const edits = (p) => ['edit', 'write', 'patch', 'multiedit'].includes(p.tool) && wire(p.state?.input?.filePath)
  const toolIcon = (s) => (s === 'completed' ? '✓' : s === 'error' ? '✗' : '…')
</script>

<div class="agent" data-testid="panel-agent">
  <div class="head">
    <button data-testid="agent-close" class="back" onclick={() => app.close()}>Editor ›</button>
    <button class="ttl ell" onclick={() => (menu = !menu)}><span class="ic acc">{I.agent}</span>opencode · {modelName} · {session ? `session ${sIdx}` : 'new'} {menu ? '▴' : '▾'}</button>
  </div>
  {#if menu}
    <div class="menu">
      <div class="cap">sessions</div>
      <button class="mi acc" onclick={() => { agent.newSession(); menu = false }}>+ new session</button>
      {#each agent.sessions.slice(0, 8) as s}
        <button class="mi" class:on={s.id === agent.sid} onclick={() => { agent.select(s.id); menu = false }}><span class="ell">{s.title || s.id}</span></button>
      {/each}
      <div class="cap">model</div>
      <button class="mi" class:on={!agent.model} onclick={() => { agent.setModel(null); menu = false }}>default{agent.defaults && Object.keys(agent.defaults).length ? ` (${Object.values(agent.defaults)[0]})` : ''}</button>
      {#each agent.providers as pr}
        {#each Object.entries(pr.models || {}) as [id, m]}
          <button class="mi" class:on={agent.model?.modelID === id && agent.model?.providerID === pr.id} onclick={() => { agent.setModel({ providerID: pr.id, modelID: id }); menu = false }}><span class="ell">{pr.name || pr.id} · {m.name || id}</span></button>
        {/each}
      {/each}
    </div>
  {/if}

  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="chat" bind:this={chat} onclick={() => inp?.blur()}>
    {#if agent.error}<div class="err">{agent.error}</div>{/if}
    {#if !agent.msgs.length}<div class="dim hint">Ask opencode to change {app.project || 'your project'}. It edits files on the PC; the editor reloads them.</div>{/if}
    {#each agent.msgs as m (m.info.id)}
      {#if m.info.role === 'user'}
        <div class="me">{m.parts.filter((p) => p.type === 'text' && !p.synthetic).map((p) => p.text).join('\n')}</div>
      {:else}
        {#each m.parts as p (p.id)}
          {#if p.type === 'text' && p.text?.trim()}
            <div class="bot">{#each blocks(p.text.trim()) as b}{#if b.code != null}<pre>{b.code}</pre>{:else}<span>{b.t}</span>{/if}{/each}</div>
          {:else if p.type === 'reasoning' && p.text?.trim()}
            <button class="think" onclick={(e) => { e.stopPropagation(); const s = new Set(openReason); s.has(p.id) ? s.delete(p.id) : s.add(p.id); openReason = s }}>
              {openReason.has(p.id) ? p.text.trim() : '▸ thinking'}</button>
          {:else if p.type === 'tool'}
            <div class="tool {p.state?.status}"><span class="ti" class:spin={p.state?.status === 'running' || p.state?.status === 'pending'}>{p.state?.status === 'running' || p.state?.status === 'pending' ? I.spin : p.state?.status === 'error' ? I.times : tIcon(p.tool)}</span><b>{p.tool}</b> <span class="ell">{toolLabel(p)}</span></div>
            {#if p.state?.status === 'error'}<div class="err sm">{p.state.error}</div>{/if}
            {#if edits(p) && p.state?.status === 'completed'}
              <div class="acts">
                <button class="btn out" onclick={(e) => { e.stopPropagation(); const w = edits(p); app.gitDiff = { project: w.split('/')[0], path: w.split('/').slice(1).join('/') }; app.pick(w.split('/')[0]); app.tab = 'git'; app.open('files') }}><span class="ic">{I.diff}</span>View diff</button>
                <button class="btn" onclick={(e) => { e.stopPropagation(); app.openFile(edits(p)) }}><span class="ic">{I.files}</span>Open file</button>
              </div>
            {/if}
          {/if}
        {/each}
        {#if m.info.error}<div class="err sm">{m.info.error.data?.message || m.info.error.name}</div>{/if}
      {/if}
    {/each}
    {#each agent.perms as pm}
      <div class="perm">
        <div><b>allow?</b> {pm.title}</div>
        <div class="acts">
          <button class="btn pri" onclick={() => agent.reply(pm, 'once')}>Once</button>
          <button class="btn" onclick={() => agent.reply(pm, 'always')}>Always</button>
          <button class="btn out" onclick={() => agent.reply(pm, 'reject')}>Reject</button>
        </div>
      </div>
    {/each}
    {#if busy}<div class="dim busy"><span class="ic spin">{I.spin}</span>{agent.status === 'retry' ? 'retrying…' : 'working…'}</div>{/if}
  </div>

  <form class="prompt" onsubmit={(e) => { e.preventDefault(); send() }}>
    <label class="f"><span class="vh">Prompt</span>
      <input data-testid="agent-prompt" class="inp" bind:this={inp} bind:value={input} placeholder="ask the agent" autocomplete="off" autocapitalize="sentences" enterkeyhint="send"></label>
    {#if busy}<button type="button" class="sq stop" onclick={() => agent.abort()} aria-label="Stop">{I.stop}</button>
    {:else}<button data-testid="agent-send" class="sq" aria-label="Send" disabled={!input.trim()}>{I.send}</button>{/if}
  </form>
</div>

<style>
  .agent { position: absolute; inset: 0; z-index: 8; display: flex; flex-direction: column; background: var(--hx-surface); animation: inR .18s ease-out; font-size: 12px; }
  .head { flex-shrink: 0; height: 26px; display: flex; align-items: center; border-bottom: 1px solid var(--hx-border); background: linear-gradient(180deg, #4A1C2E, var(--hx-surface)); }
  .back { height: 26px; padding: 0 8px; color: var(--hx-accent); font-weight: 600; }
  .ttl { flex: 1; height: 26px; text-align: right; padding-right: 6px; color: var(--hx-muted); font-size: 11px; }
  .menu { flex-shrink: 0; max-height: 55%; overflow-y: auto; display: flex; flex-direction: column; padding: 4px 8px; background: var(--hx-panel); border-bottom: 1px solid var(--hx-accent); }
  .menu .cap { padding: 6px 0 2px; }
  .mi { height: 26px; text-align: left; padding: 0 6px; display: flex; align-items: center; }
  .mi.on { background: var(--hx-plum); color: var(--hx-fg); font-weight: 600; }
  .chat { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; padding: 4px; display: flex; flex-direction: column; gap: 3px; }
  .hint { padding: 6px 2px; line-height: 17px; }
  .me { align-self: flex-end; max-width: 88%; background: linear-gradient(180deg, #7A3550, var(--hx-plum)); border-right: 2px solid var(--hx-accent); animation: fade .15s; padding: 3px 6px; line-height: 16px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .bot { max-width: 100%; background: var(--hx-panel); border-left: 2px solid var(--hx-rose); animation: fade .15s; padding: 3px 6px; line-height: 16px; white-space: pre-wrap; overflow-wrap: anywhere; min-width: 0; }
  .bot pre { margin: 4px 0; padding: 4px 6px; background: var(--hx-night); font: inherit; font-size: 11px; white-space: pre-wrap; word-break: break-all; }
  .think { text-align: left; color: var(--hx-dim); font-style: italic; white-space: pre-wrap; overflow-wrap: anywhere; line-height: 16px; }
  .tool { display: flex; gap: 6px; align-items: center; font-size: 11px; color: var(--hx-muted); min-width: 0; padding: 1px 4px; background: rgba(29,9,18,.45); }
  .tool b { color: var(--hx-fg); font-weight: 600; } .ti { width: 14px; text-align: center; color: var(--hx-accent); } .tool.completed .ti { color: var(--hx-add); } .tool.error .ti { color: var(--hx-err); } .tool.running .ti { color: var(--hx-warn); }
  .acts { display: flex; gap: var(--gap); flex-wrap: wrap; }
  .err { color: var(--hx-err); overflow-wrap: anywhere; } .sm { font-size: 11px; }
  .perm { border: 1px solid var(--hx-warn); padding: 6px; display: flex; flex-direction: column; gap: 6px; overflow-wrap: anywhere; }
  .busy { font-size: 11px; }
  .prompt { flex-shrink: 0; display: flex; gap: var(--gap); padding: 3px; border-top: 1px solid var(--hx-border); background: var(--hx-bg); }
  .f { flex: 1; min-width: 0; } .f .inp { border-color: var(--hx-accent); }
  .sq { width: 32px; height: 32px; flex-shrink: 0; background: linear-gradient(180deg, #964A65, #843D57); border: 1px solid var(--hx-rose); font-size: 14px; }
  .stop { background: var(--hx-err); color: var(--hx-night); font-size: 12px; }
</style>
