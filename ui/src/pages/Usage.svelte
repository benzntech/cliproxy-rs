<script lang="ts">
  import { store, every } from "../store.svelte";
  import { api, download, missing, text } from "../api";
  import { buckets, sumBuckets, sum, label, provider, cleanEvent, usageStats, estimateCost, toCsv, readPath, flag, type Buckets, type Data, type Event, type Rate } from "../core";
  import Grille from "../Grille.svelte";
  import BarChart from "../BarChart.svelte";
  import Missing from "../Missing.svelte";

  const keys = store.apiUsage;
  keys.load();
  const usageEnabled = $derived(readPath(store.config.data || {}, "observability/usage/usage-statistics-enabled", false) === true);
  $effect(() => every(15_000, () => Promise.all([store.creds.load(true), keys.load(true)])));
  const toBuckets = (rows: Data[]): Buckets => ({
    total: rows.map((b) => (b.success || 0) + (b.failed || 0)),
    failed: rows.map((b) => b.failed || 0),
  });
  const rows = $derived.by(() => {
    const out = new Map<string, { name: string; via: string; b: Buckets | null }>();
    for (const a of store.creds.data || []) {
      const p = provider(a);
      const prev = out.get(`a:${p}`);
      out.set(`a:${p}`, { name: label(p), via: "Accounts", b: sumBuckets([prev?.b || null, buckets(a)]) });
    }
    for (const [p, entries] of Object.entries<Data>(keys.data || {}))
      out.set(`k:${p}`, {
        name: label(p),
        via: "API keys",
        b: sumBuckets(Object.values<Data>(entries).map((e) => toBuckets(e.recent_requests || []))),
      });
    return [...out.values()].sort((x, y) => sum(y.b?.total || []) - sum(x.b?.total || []));
  });
  const max = $derived(Math.max(1, ...rows.flatMap((r) => r.b?.total || [])));

  // Live view drains GET /observability/usage/queue, which other collectors may share.
  let live = $state(false),
    events = $state.raw<Event[]>([]),
    problem = $state("");
  const stats = $derived(usageStats(events));
  $effect(() =>
    every(3000, async () => {
      if (!live) return;
      try {
        const got = await api("/observability/usage/queue?count=500");
        const cutoff = Date.now() - 60 * 60_000;
        if (Array.isArray(got) && got.length)
          events = [...events, ...got.filter((r) => r && typeof r === "object").map(cleanEvent)].filter((e) => e.at > cutoff).slice(-2000);
        problem = "";
      } catch (e) {
        problem = e instanceof Error ? e.message : String(e);
        live = false;
      }
    }),
  );
  const fmt = (n: number | null, unit = "") => (n === null ? "—" : `${n.toLocaleString()}${unit}`);
  const time = (t: number) => new Date(t).toLocaleTimeString([], { hourCycle: "h23", hour: "2-digit", minute: "2-digit", second: "2-digit" });

  // Cost: built-in rates, overridable per model pattern. Rates are in USD per 1M tokens.
  type Pricing = Record<string, { input: number; cached: number; write: number; output: number }>;
  let pricing = $state<Pricing>({});
  const stored = flag.get("pricing");
  if (stored) {
    try {
      pricing = JSON.parse(stored) as Pricing;
    } catch {}
  }
  const rates = $derived<Record<string, Rate>>(
    Object.fromEntries(Object.entries(pricing).map(([m, p]) => [m, [p.input, p.cached, p.write, p.output] as Rate])),
  );
  const cost = $derived(estimateCost(events, rates));
  const usd = (n: number) => (n >= 0.01 ? `$${n.toFixed(2)}` : n > 0 ? `<$0.01` : "$0.00");
  let editing = $state(false);
  let draft = $state<Pricing>({});
  function openPricing() {
    draft = JSON.parse(JSON.stringify(pricing));
    editing = true;
  }
  function addRate() {
    draft = { ...draft, "": { input: 1, cached: 0.1, write: 1, output: 4 } };
  }
  function savePricing() {
    pricing = Object.fromEntries(Object.entries(draft).filter(([m]) => m.trim()).map(([m, p]) => [m.trim(), p]));
    flag.set("pricing", JSON.stringify(pricing));
    editing = false;
  }
  function resetPricing() {
    pricing = {};
    flag.set("pricing", "");
    editing = false;
  }
  function exportEvents(format: "json" | "csv") {
    if (format === "json") return download(new Blob([JSON.stringify(events, null, 2)], { type: "application/json" }), "usage.json");
    const csv = toCsv(
      ["at", "model", "provider", "auth", "apiKey", "status", "failed", "latency", "ttft", "input", "output", "reasoning", "cacheRead", "cacheWrite"],
      events.map((e) => [new Date(e.at).toISOString(), e.model, e.provider, e.auth, e.apiKey, e.status, e.failed, e.latency, e.ttft, e.input, e.output, e.reasoning, e.cacheRead, e.cacheWrite]),
    );
    download(new Blob([csv], { type: "text/csv" }), "usage.csv");
  }
  const breakdown = $derived<(typeof stats)["models"]>(stats.models);
  let groupBy = $state<"models" | "providers" | "auths" | "apiKeys">("models");
</script>

<div class="head"><h1>Usage</h1></div>
<Missing actions={[["GET", "/observability/usage/queue?count=0", "the live request view"]]} />

<section class="section">
  <div class="section-head"><h2>Last 200 minutes</h2><span class="legend">Reported by the server · 10-minute buckets</span></div>
  {#if rows.length}
    <ul class="list">
      {#each rows as r}
        <li class="item usage-row">
          <span class="name grow"><strong>{r.name}</strong><small>{r.via}</small></span>
          {#if r.b}<Grille data={r.b} {max} /><span class="num count">{sum(r.b.total).toLocaleString()}</span><span class="num count legend"
              >{sum(r.b.failed) ? `${sum(r.b.failed)} failed` : ""}</span
            >{:else}<span class="legend">Not reported</span>{/if}
        </li>
      {/each}
    </ul>
  {:else}<p class="muted">{store.creds.error ? text(store.creds.error) : store.creds.data ? "No traffic sources yet." : "Loading…"}</p>{/if}
  {#if keys.error}<p class="note"><span class="lamp {missing(keys.error) ? 'off' : 'bad'}"></span>{missing(keys.error) ? "API-key traffic is not reported by this server." : text(keys.error)}</p>{/if}
</section>

<section class="section">
  <div class="section-head">
    <h2>Live requests</h2>
    <button
      class="key"
      disabled={!store.can("GET", "/observability/usage/queue")}
      aria-pressed={live}
      onclick={() => {
        if (live || confirm("The live view takes records off the server’s usage queue; other readers of that queue will miss them. Start?")) live = !live;
      }}><span class="lamp {live ? 'ok live' : 'off'}"></span>{live ? "Stop" : "Start live view"}</button
    >
  </div>
  {#if problem}<p class="note error" role="alert"><span class="lamp bad"></span>{problem}</p>{/if}
  {#if store.config.data && !usageEnabled}
    <div class="row">
      <p class="note grow"><span class="lamp warn"></span>Server usage queue is off (<code>observability.usage.usage-statistics-enabled</code>).</p>
      <button class="key small" disabled={store.busy} onclick={() => store.act(() => store.replace("observability/usage/usage-statistics-enabled", false, true, false), "Live usage enabled.")}>Enable live usage</button>
    </div>
  {/if}
  {#if !events.length}
    <p class="muted">
      {live
        ? "Listening for requests…"
        : "Model, latency and tokens per request, kept in this tab only."}
    </p>
  {:else}
    <div class="window display live-readings">
      <div class="reading"><span class="legend">Requests</span><strong>{fmt(stats.count)}</strong><span class="legend">{stats.failed} failed</span></div>
      <div class="reading"><span class="legend">Latency, p50 / p95</span><strong>{fmt(stats.latency)}<small>&nbsp;ms</small></strong><span class="legend">first token {fmt(stats.ttft, " ms")} / {fmt(stats.ttft95, " ms")}</span></div>
      <div class="reading"><span class="legend">Tokens</span><strong>{fmt(stats.input + stats.output + stats.reasoning)}</strong><span class="legend">{fmt(stats.input)} in · {fmt(stats.output)} out · {fmt(stats.reasoning)} reasoning</span></div>
      <div class="reading"><span class="legend">Cache</span><strong>{stats.cacheHit ?? "—"}<small>{stats.cacheHit !== null ? "%" : ""}</small></strong><span class="legend">{fmt(stats.cacheRead)} read · {fmt(stats.cacheWrite5m || stats.cacheWrite)} write</span></div>
    </div>

    <div class="section-head">
      <h3>Breakdown</h3>
      <div class="seg" role="group" aria-label="Group by">
        {#each [["models", "Model"], ["providers", "Provider"], ["auths", "Account"], ["apiKeys", "Client key"]] as [k, name]}
          <button aria-pressed={groupBy === k} onclick={() => (groupBy = k as typeof groupBy)}>{name}</button>
        {/each}
      </div>
    </div>
    <BarChart rows={(stats[groupBy] as typeof breakdown).map((g) => ({ label: g.name, value: g.input + g.output + g.reasoning }))} unit=" tok" />
    <div class="row">
      <span class="legend">Estimated cost {usd(cost.usd)}{cost.unpriced ? ` · ${cost.unpriced} unpriced` : ""}</span>
      <button class="key small quiet" onclick={openPricing}>Edit pricing</button>
      <button class="key small quiet" disabled={!events.length} onclick={() => exportEvents("csv")}>Export CSV</button>
      <button class="key small quiet" disabled={!events.length} onclick={() => exportEvents("json")}>Export JSON</button>
    </div>
    {#if editing}
      <div class="stack">
        <span class="legend">USD per 1M tokens, matched by model name substring.</span>
        {#each Object.entries(draft) as [m, p], pi (pi)}
          <div class="form">
            <label class="field">Model pattern<input value={m} placeholder="claude-sonnet" onchange={(e) => { const n = e.currentTarget.value; const v = draft[m]; delete draft[m]; draft[n] = v; draft = { ...draft }; }} /></label>
            <label class="field">Input<input type="number" step="0.01" bind:value={p.input} /></label>
            <label class="field">Cached<input type="number" step="0.01" bind:value={p.cached} /></label>
            <label class="field">Write<input type="number" step="0.01" bind:value={p.write} /></label>
            <label class="field">Output<input type="number" step="0.01" bind:value={p.output} /></label>
            <button class="key small quiet danger" onclick={() => { delete draft[m]; draft = { ...draft }; }}>Remove</button>
          </div>
        {/each}
        <div class="row">
          <button class="key small" onclick={addRate}>Add rate</button>
          <button class="key small primary" onclick={savePricing}>Save pricing</button>
          <button class="key small quiet" onclick={resetPricing}>Reset to built-in</button>
          <button class="key small quiet" onclick={() => (editing = false)}>Cancel</button>
        </div>
      </div>
    {/if}

    <ul class="list">
      <li class="item usage-model legend" aria-hidden="true"><span>Model</span><span class="count">Requests</span><span class="count">Failed</span><span class="count">Tokens</span></li>
      {#each stats.models as m (m.name)}
        <li class="item usage-model">
          <code class="ellipsis">{m.name}</code><span class="num count">{m.count}</span><span class="num count">{m.failed || ""}</span><span class="num count">{(m.input + m.output + m.reasoning).toLocaleString()}</span>
        </li>
      {/each}
    </ul>
    <h3>Latest</h3>
    <ul class="list">
      {#each events.slice(-30).reverse() as e}
        <li class="item usage-event">
          <span class="lamp {e.failed ? 'bad' : 'ok'}"></span>
          <span class="legend">{time(e.at)}</span>
          <code class="ellipsis grow">{e.model}</code>
          <span class="num">{e.latency} ms · {e.failed ? `HTTP ${e.status || "?"}` : `${e.input + e.output} tok`}</span>
          <a class="legend mono ellipsis" href={`#logs/${encodeURIComponent(e.id)}`} title={e.id}>{e.id}</a>
        </li>
      {/each}
    </ul>
  {/if}
</section>
