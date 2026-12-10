<script>
  // Code stats for the folder in view, like the bottom of helide's file tree: scc's lines of code by
  // language, then what a team (COCOMO) and a model (LOCOMO) would take to write it. One line until
  // tapped, so it doesn't eat the tree on a phone.
  import { api, qs } from '../lib/api.js'
  import { grouped, short, dollars, size, duration } from '../lib/stats.js'
  let { dir } = $props()
  let open = $state(false)
  let st = $state.raw(null)      // the reply, or {error}
  const cache = new Map()
  let t = 0
  $effect(() => {
    const d = dir
    clearTimeout(t)
    if (!d) { st = null; return }
    if (cache.has(d)) { st = cache.get(d); return }
    st = null
    t = setTimeout(async () => {
      let r
      try { r = await api('/api/stats?' + qs({ path: d })) } catch (e) { r = { error: e.message } }
      cache.set(d, r)
      if (dir === d) st = r
    }, 300)
  })
  const line = $derived.by(() => {
    if (!st) return 'counting…'
    if (st.error) return st.error
    if (!st.code) return 'no code here'
    const top = st.langs.slice(0, 2).map((l) => `${l.name.toLowerCase()} ${short(l.code)}`).join(' · ')
    return `${top} · ${grouped(st.files)} files · team ${dollars(st.cost)}`
  })
  const name = $derived(dir?.split('/').pop() || '')
</script>

{#if dir}
  <div class="cs" class:open data-testid="code-stats">
    <button class="one" onclick={() => (open = !open)} aria-expanded={open}>
      <span class="ell">{line}</span><span class="dim fold">{open ? '▾' : '▸'}</span>
    </button>
    {#if open && st && !st.error && st.code}
      <div class="full" data-testid="code-stats-full">
        <div class="rule"><b>{name}</b></div>
        <div class="tot">{grouped(st.code)} code · {grouped(st.files)} files · {size(st.bytes)}</div>
        {#each st.langs.slice(0, 6) as l}
          <div class="lg"><span class="ln ell">{l.name}</span><span class="bar"><span style="width:{(l.code / st.code) * 100}%"></span></span><span class="n">{grouped(l.code)}</span></div>
        {/each}
        {#if st.langs.length > 6}<div class="dim">{st.langs.length - 6} more · {grouped(st.langs.slice(6).reduce((a, l) => a + l.code, 0))}</div>{/if}
        <div class="est">team {dollars(st.cost)} · {st.months.toFixed(1)} mo · {st.people.toFixed(1)} people</div>
        <div class="est">model {dollars(st.llmCost)} · {duration(st.llmSeconds)} · review {st.llmReviewHours.toFixed(1)} h</div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .cs { flex-shrink: 0; border-top: 1px solid var(--hx-border); margin-top: 2px; }
  .one { width: 100%; height: 24px; display: flex; align-items: center; gap: 6px; padding: 0 4px; font-size: 10.5px; color: var(--hx-muted); text-align: left; }
  .one .ell { flex: 1; min-width: 0; }
  .fold { font-size: 9px; }
  .full { padding: 2px 4px 6px; font-size: 11px; display: flex; flex-direction: column; gap: 2px; }
  .full .rule b { color: var(--hx-accent); }
  .tot { font-weight: 600; }
  .lg { display: flex; align-items: center; gap: 6px; }
  .ln { width: 34%; color: var(--hx-muted); }
  .bar { flex: 1; height: 6px; background: var(--hx-night); }
  .bar span { display: block; height: 100%; background: var(--hx-accent); }
  .n { min-width: 6ch; text-align: right; }
  .est { color: var(--hx-muted); }
</style>
