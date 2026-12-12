<script lang="ts">
  import { tick } from "svelte";
  import { store, every } from "../store.svelte";
  import { clientModels, pluginRoute, text, base } from "../api";
  import {
    buckets, sumBuckets, sum, credState, credName, provider, label, readPath, newKey, ago,
    strategy, flag, findRouterPlugin, apiKeySummary, mergeModelStats, parseOmniRouteHTML,
    filterHealth, parseCombos, type Data, type Lamp, type OmniRouteSnapshot,
  } from "../core";
  import { checkAll, canCheck, limits } from "../quota";
  import Grille from "../Grille.svelte";
  import Load from "../Load.svelte";
  import Meter from "../Meter.svelte";

  store.apiUsage.load();
  if (!store.plugins.data) store.plugins.load();

  const router = $derived(findRouterPlugin(store.plugins.data || [], store.config.data || {}));
  const routerName = $derived(router.id === "cpa-smart-router" ? "Smart Router" : router.id);
  let snap = $state.raw<OmniRouteSnapshot | null>(null);
  let snapErr = $state("");
  let refreshing = $state(false);
  let showModels = $state(false);
  let modelQ = $state("");
  let modelStatus = $state("all");

  async function loadRouter(reset = false) {
    if (!router.active) return;
    refreshing = true;
    snapErr = "";
    try {
      const m = reset && !router.menuPath.startsWith("/v0/resource/") ? "POST" : "GET";
      const r = await pluginRoute(`${router.menuPath}${reset ? "?action=reset" : ""}`, m);
      snap = parseOmniRouteHTML(r.body);
      if (reset) store.notify("Cooldowns and failures reset.");
    } catch (e) {
      snapErr = text(e);
    } finally {
      refreshing = false;
    }
  }
  $effect(() => {
    if (router.active) loadRouter();
    else snap = null;
  });
  $effect(() => every(10_000, () => Promise.all([store.creds.load(true), store.apiUsage.load(true), router.active ? loadRouter() : Promise.resolve()])));

  const rows = $derived(
    (store.creds.data || []).map((a) => ({ a, b: buckets(a), s: credState(a) })),
  );
  const keySummary = $derived(apiKeySummary(store.apiUsage.data || {}, store.config.data || {}));
  const traffic = $derived(sumBuckets([...rows.map((r) => r.b), keySummary.buckets]));
  const max = $derived(Math.max(1, ...rows.flatMap((r) => r.b?.total || []), ...keySummary.rows.flatMap((r) => r.buckets?.total || [])));
  const total = $derived(traffic ? sum(traffic.total) : 0);
  const failed = $derived(traffic ? sum(traffic.failed) : 0);
  const count = (lamp: string) => rows.filter((r) => r.s.lamp === lamp).length;
  const groups = $derived(
    [...new Set(rows.map((r) => provider(r.a)))].map((p) => ({
      p,
      rows: rows.filter((r) => provider(r.a) === p),
    })),
  );
  const routing = $derived(readPath(store.config.data || {}, "routing", {}) as Data);
  const combos = $derived(parseCombos(readPath(store.config.data || {}, `${router.rawPath}/combos`, [])));
  const modelRows = $derived(mergeModelStats(snap, store.creds.data || []));
  const modelsShown = $derived(filterHealth(modelRows, modelQ, modelStatus, (r) => r.model));
  const hasAny = $derived(rows.length > 0 || keySummary.rows.length > 0 || modelRows.length > 0 || router.active);
  const fmt = (n: number) => n.toLocaleString();
  // One row per provider across OAuth accounts and API-key groups, for the summary strip.
  const providerRows = $derived.by(() => {
    const map = new Map<string, { provider: string; ready: number; cooling: number; failing: number; req: number }>();
    const get = (p: string) => map.get(p) || { provider: p, ready: 0, cooling: 0, failing: 0, req: 0 };
    for (const r of rows) {
      const g = get(provider(r.a));
      const lamp = r.s.lamp;
      if (lamp === "ok") g.ready++;
      else if (lamp === "warn") g.cooling++;
      else if (lamp === "bad") g.failing++;
      g.req += r.b ? sum(r.b.total) : 0;
      map.set(g.provider, g);
    }
    for (const k of keySummary.rows) {
      const g = get(k.provider);
      g.ready += k.keys;
      g.req += k.buckets ? sum(k.buckets.total) : 0;
      map.set(k.provider, g);
    }
    return [...map.values()].sort((a, b) => b.req - a.req || a.provider.localeCompare(b.provider));
  });

  // First run. The card opens when this server has no accounts and stays, in this browser, until
  // its three steps are done or it is dismissed. A server that already had accounts never shows it,
  // so an established setup looks as it always did.
  const keys = $derived(readPath(store.config.data || {}, "access/api-keys", []) as string[]);
  const served = $derived(rows.some((r) => r.a.success || r.a.failed || (r.b && sum(r.b.total))) || keySummary.total > 0);
  let start = $state(flag.get("start"));
  let tested = $state(flag.get("start-test") === "1");
  let probe = $state<{ lamp: Lamp; text: string } | null>(null);
  const steps = $derived([
    {
      done: rows.length > 0 || keySummary.rows.length > 0,
      title: "Connect an account",
      text: "Sign in on the provider’s own page, or add a provider API key. The proxy keeps the token, never your password.",
      href: "#connect",
      action: "Connect account",
    },
    keys.length
      ? {
          done: served || flag.get("start-tool") === "1",
          title: "Point a tool at the proxy",
          text: "Copy the settings for Claude Code, Codex CLI, Cursor or an SDK, with this address and your key filled in.",
          href: "#use",
          action: "Use with tools",
        }
      : {
          done: false,
          title: "Point a tool at the proxy",
          text: "Tools send a client key, a password for this proxy. Without one, anyone who can reach this address can use your accounts.",
          run: createKey,
          action: "Create a client key",
        },
    {
      done: served || tested,
      title: "Send a test request",
      text: "Asks this proxy for its models with your client key, as a tool would. It uses none of your plan’s limits.",
      run: test,
      action: "Send test request",
      off: !keys.length,
    },
  ]);
  const left = $derived(steps.filter((s) => !s.done).length);
  const next = $derived(steps.findIndex((s) => !s.done));
  $effect(() => {
    if (start || !store.creds.data || store.creds.data.length || keySummary.rows.length) return;
    start = "open";
    flag.set("start", start);
  });
  $effect(() => {
    if (start !== "open" || left || !store.creds.data) return;
    start = "done";
    flag.set("start", start);
  });
  const setup = $derived(start === "open" && store.config.data && store.creds.data && left > 0);
  function dismiss() {
    start = "dismissed";
    flag.set("start", start);
    document.getElementById("main")?.focus();
  }
  async function createKey() {
    if (!(await store.act(() => store.replace("access/api-keys", keys, [...keys, newKey()]), "Client key created."))) return;
    // The button is gone now; continue at the next step unless the user already moved on.
    await tick();
    if (document.activeElement === document.body) document.querySelector<HTMLElement>(".start .key.primary")?.focus();
  }
  async function test() {
    probe = { lamp: "off", text: "Sending…" };
    try {
      const ids = await clientModels(keys[0]);
      if (!ids.length) {
        probe = { lamp: "warn", text: "The proxy answered, but no models are available yet. Connect an account first." };
        return;
      }
      probe = { lamp: "ok", text: `It works: this proxy serves ${ids.length} model${ids.length > 1 ? "s" : ""} to your tools.` };
      tested = true;
      flag.set("start-test", "1");
      if (!steps.some((s) => !s.done)) store.notify("All set. Your tools can use this proxy now.");
    } catch (e) {
      probe = { lamp: "bad", text: e instanceof Error ? e.message : "Cannot reach the proxy." };
    }
  }

  const limited = $derived(rows.map((r) => ({ a: r.a, l: limits(r.a) })).filter((x) => x.l));
  const checkable = $derived(rows.some((r) => canCheck(r.a)));
  let checking = $state(false);
  async function checkLimits() {
    checking = true;
    await checkAll(store.creds.data || []);
    checking = false;
  }
</script>

<div class="head">
  <h1>Overview</h1>
  <a class="key primary" href="#connect"><svg class="i" aria-hidden="true"><use href="#i-plus" /></svg>Connect account</a>
</div>

{#if setup}
  <section class="window start" aria-labelledby="start">
    <div class="section-head">
      <h2 id="start">Get started<small>{3 - left} of 3 done</small></h2>
      <button class="key quiet small" onclick={dismiss}>Dismiss</button>
    </div>
    <ol class="list">
      {#each steps as s, i}
        <li class:done={s.done}>
          {#if s.done}<svg class="i mark" aria-hidden="true"><use href="#i-check" /></svg>{:else}<span class="lamp off"></span>{/if}
          <span class="grow"
            ><strong>{s.title}</strong>{#if s.done}<span class="sr">, done</span>{/if}
            {#if i === 2 && probe}<span class="note" role="status"
                >{#if !s.done}<span class="lamp {probe.lamp}" class:live={probe.text.endsWith("…")}></span>{/if}{probe.text}</span
              >{:else if !s.done}<small>{s.text}</small>{/if}</span
          >
          {#if !s.done}
            {#if s.href}<a class="key small {i === next ? 'primary' : ''}" href={s.href}>{s.action}</a
              >{:else}<button class="key small {i === next ? 'primary' : ''}" disabled={store.busy || s.off} onclick={s.run}>{s.action}</button>{/if}
          {/if}
        </li>
      {/each}
    </ol>
  </section>
{/if}

<Load res={store.creds} what="Credentials">
  {#snippet children(list)}
    {#if hasAny}
      <section class="window display" aria-label="Last 200 minutes">
        <div class="reading traffic">
          <span class="legend">Requests · last 200 min</span>
          <strong>{traffic ? fmt(total) : "—"}</strong>
          {#if traffic}
            <Grille data={traffic} max={Math.max(1, ...traffic.total)} d={10} gap={6} stack={5} />
            <span class="axis legend" aria-hidden="true"><span>−200 min</span><span>now</span></span>
          {:else}<span class="legend">Not reported by this server</span>{/if}
        </div>
        <div class="reading">
          <span class="legend">Ready</span>
          <strong>{count("ok")}<small>&nbsp;of {list.length}</small></strong>
          <span class="legend"
            >{[
              count("warn") && `${count("warn")} cooling`,
              count("bad") && `${count("bad")} failing`,
              count("off") && `${count("off")} disabled`,
              keySummary.rows.length && `${keySummary.rows.length} key provider${keySummary.rows.length > 1 ? "s" : ""}`,
            ]
              .filter(Boolean)
              .join(" · ") || "All credentials ready"}</span
          >
        </div>
        <div class="reading">
          <span class="legend">Success</span>
          <strong
            >{traffic && total ? `${(((total - failed) / total) * 100).toFixed(total - failed === total ? 0 : 1)}` : "—"}<small
              >{traffic && total ? "%" : ""}</small
            ></strong
          >
          <span class="legend"
            >{!traffic ? "Not reported" : total ? `${fmt(failed)} failed` : "No requests yet"}{#if traffic && !total}<span class="hint">{" · "}<a href="#use">Set up a tool</a></span>{/if}</span
          >
        </div>
        <p class="routing legend">
          Routing <b>{strategy(routing.strategy, store.kind === "rust").name.toLowerCase()}</b>
          {#if routing.retry?.["request-retry"] !== undefined}· {routing.retry["request-retry"]} retries{/if}
          {#if routing["session-affinity"]}· session affinity{/if}
          {#if router.active}· <a href="#routing">{routerName} ({combos.length} combos)</a>{/if}
        </p>
      </section>

      {#if providerRows.length}
        <section class="section">
          <div class="section-head">
            <h2>Providers <span>{providerRows.length}</span></h2>
            <a class="key quiet small" href="#providers">Manage <svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg></a>
          </div>
          <p class="row legend"><span>Endpoints</span>
            <button class="chip" onclick={() => store.act(() => navigator.clipboard.writeText(`${base}/v1`), "Copied.")}>{base}/v1</button>
            <button class="chip" onclick={() => store.act(() => navigator.clipboard.writeText(`${base}/v1/messages`), "Copied.")}>{base}/v1/messages</button>
            {#if combos.length && router.active}<a class="chip" href="#routing">{combos.length} combo{combos.length > 1 ? "s" : ""}</a>{/if}
          </p>
          <ul class="list">
            {#each providerRows as p (p.provider)}
              <li>
                <a class="item usage-row" href="#accounts">
                  <span class="name grow"><strong>{label(p.provider)}</strong><small>{[p.ready && `${p.ready} ready`, p.cooling && `${p.cooling} cooling`, p.failing && `${p.failing} failing`].filter(Boolean).join(" · ") || "no accounts"}</small></span>
                  <span class="num count">{fmt(p.req)}</span>
                  <span class="state-label">{p.failing ? "Needs attention" : p.cooling ? "Cooling" : "Ready"}</span>
                </a>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      {#if snap?.cards.length}
        <section class="section">
          <div class="section-head">
            <h2>Router summary</h2>
            <button class="key quiet small" disabled={refreshing} onclick={() => loadRouter()}>{refreshing ? "Refreshing…" : "Refresh"}</button>
            <button class="key quiet small" disabled={refreshing || store.busy} onclick={() => loadRouter(true)}>Reset cooldowns</button>
            <a class="key quiet small" href="#routing">Routing & combos <svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg></a>
          </div>
          <div class="chips">
            {#each snap.cards as card}<span class="chip">{card.label}: <strong>{card.value}</strong></span>{/each}
          </div>
        </section>
      {:else if snapErr}
        <p class="note error"><span class="lamp bad"></span>{routerName}: {snapErr}</p>
      {/if}

      <section class="section">
        <div class="section-head">
          <h2>Model statistics{#if modelRows.length} <span>{modelsShown.length}</span>{/if}</h2>
          {#if modelRows.length}
            <button class="key quiet small" onclick={() => (showModels = !showModels)}>{showModels ? "Hide table" : `Show ${modelRows.length} models`}</button>
          {/if}
          <a class="key quiet small" href="#usage">Live usage</a>
          <a class="key quiet small" href="#routing">Combos & Routing <svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg></a>
        </div>
        {#if modelRows.length && showModels}
          <div class="row">
            <input class="grow" placeholder="Filter models…" bind:value={modelQ} />
            {#each ["all", "ready", "cooling"] as st}
              <button type="button" class="key small {modelStatus === st ? 'primary' : ''}" onclick={() => (modelStatus = st)}>{st}</button>
            {/each}
          </div>
          <div class="table-wrap">
            <table>
              <thead><tr><th>Model</th><th class="count">Req</th><th class="count">Fail</th><th class="count">Mismatch</th><th class="count">Tokens</th><th>Status</th></tr></thead>
              <tbody>
                {#each modelsShown as m (m.model)}
                  <tr>
                    <td><code>{m.model}</code></td>
                    <td class="num count">{fmt(m.requests)}</td>
                    <td class="num count">{fmt(m.failures)}</td>
                    <td class="num count">{fmt(m.mismatches)}</td>
                    <td class="num count">{fmt(m.tokens)}</td>
                    <td><span class="lamp {m.status.toLowerCase() === 'ready' ? 'ok' : 'warn'}"></span> {m.status}</td>
                  </tr>
                {:else}
                  <tr><td colspan="6" class="muted">No models match.</td></tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if !modelRows.length}
          <p class="muted">
            {#if router.active}No model requests recorded by {routerName} yet.{:else}Enable a router plugin on <a href="#plugins">Plugins</a> for cumulative per-model statistics, or open <a href="#usage">Usage</a> for live per-request model stats.{/if}
          </p>
        {/if}
      </section>

      {#if keySummary.rows.length}
        <section class="section">
          <div class="section-head">
            <h2>Provider API keys <span>{keySummary.rows.length}</span></h2>
            <a class="key quiet small" href="#providers">Manage <svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg></a>
          </div>
          <ul class="list creds">
            {#each keySummary.rows as k (k.provider)}
              <li>
                <a class="item" href="#providers">
                  <span class="lamp {k.keys ? 'ok' : 'off'}"></span>
                  <span class="name grow"><strong>{label(k.provider)}</strong><small>{k.keys} key{k.keys === 1 ? "" : "s"}{k.success + k.failed ? ` · ${fmt(k.success)} ok · ${fmt(k.failed)} failed` : ""}</small></span>
                  {#if k.buckets}<Grille data={k.buckets} {max} />{:else}<span class="legend">No recent traffic</span>{/if}
                  <span class="num count">{k.buckets ? fmt(sum(k.buckets.total)) : "—"}</span>
                  <span class="state-label">{k.failed && k.buckets && sum(k.buckets.failed) ? `${sum(k.buckets.failed)} failed` : "Active"}</span>
                </a>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      <section class="section">
        <div class="section-head">
          <h2>Credentials</h2>
          {#if checkable}<button class="key quiet small" disabled={checking} onclick={checkLimits}
              >{checking ? "Checking limits…" : "Check limits"}</button
            >{/if}
          <a class="key quiet small" href="#accounts">Manage <svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg></a>
        </div>
        <ul class="list creds">
          {#each groups as g (g.p)}
            <li class="group">{label(g.p)}<span>{g.rows.length}</span></li>
            {#each g.rows as r (`${r.a.name}\u0000${r.a.auth_index}`)}
              <li>
                <a class="item" href={`#accounts/${encodeURIComponent(r.a.id || r.a.name)}`}>
                  <span class="lamp {r.s.lamp}"></span>
                  <span class="name grow"
                    ><strong>{credName(r.a)}</strong><small>{r.a.note || label(provider(r.a))}</small></span
                  >
                  {#if r.b}<Grille data={r.b} {max} />{:else}<span class="legend">No history reported</span>{/if}
                  <span class="num count">{r.b ? fmt(sum(r.b.total)) : "—"}</span>
                  <span class="state-label">{r.s.label}</span>
                </a>
              </li>
            {/each}
          {/each}
          <li>
            <a class="item add" href="#connect"><span class="lamp off"></span>Connect another account</a>
          </li>
        </ul>
      </section>

      {#if limited.length}
        <section class="section">
          <div class="section-head"><h2>Limits</h2></div>
            <ul class="list limits">
              {#each limited as x (`${x.a.name}\u0000${x.a.auth_index}`)}
                <li class="item">
                  <span class="name"><strong>{credName(x.a)}</strong><small>{label(provider(x.a))}{x.l && "at" in x.l && x.l.at ? ` · ${ago(x.l.at)}` : ""}</small></span>
                  <div class="windows">
                    {#if x.l && "windows" in x.l}
                      {#each x.l.windows as w}<Meter {w} />{:else}<span class="legend">No usage windows reported.</span>{/each}
                    {/if}
                    {#if x.l && "error" in x.l}<p class="note error grow" role="status"><span class="lamp bad"></span>{x.l.error}</p>{/if}
                  </div>
                </li>
              {/each}
            </ul>
        </section>
      {/if}
    {/if}
  {/snippet}
</Load>
