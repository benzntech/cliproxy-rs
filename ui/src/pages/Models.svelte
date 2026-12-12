<script lang="ts">
  import { store, Res } from "../store.svelte";
  import { api, clientModels } from "../api";
  import { readPath, label, type Data } from "../core";
  import Load from "../Load.svelte";

  const channels = ["claude", "codex", "antigravity", "kimi", "xai", "meta", "vertex", "aistudio"];
  let channel = $state("claude");
  let alias = $state({ name: "", alias: "", fork: false, display: "", force: false }),
    pattern = $state("");
  let view = $state<"catalog" | "live">("catalog");
  let live = $state<string[] | "">("");
  const clientKey = $derived((readPath(store.config.data || {}, "access/api-keys", []) as string[]).filter(Boolean)[0] || "");
  const aliases = $derived(readPath(store.config.data || {}, `oauth/model-alias/${channel}`, []) as Data[]);
  const excluded = $derived(readPath(store.config.data || {}, `oauth/excluded-models/${channel}`, []) as string[]);
  // Live availability: a model with an active model-scoped cooldown on any account is cooling.
  const cooling = $derived.by(() => {
    const map = new Map<string, number>();
    for (const a of store.creds.data || [])
      for (const c of Array.isArray(a.cooldowns) ? a.cooldowns : [])
        if (c.scope === "model" && c.model_key && Date.parse(c.retry_at) > Date.now()) map.set(c.model_key, (map.get(c.model_key) || 0) + 1);
    return map;
  });
  let catalog = $state.raw<Res<Data[]>>();
  $effect(() => {
    const c = channel;
    const r = new Res<Data[]>(async () => (await api(`/routing/model-definitions/${encodeURIComponent(c)}`)).models || []);
    catalog = r;
    r.load();
  });
  async function loadLive() {
    if (!clientKey) return store.notify("Create a client key first.", true);
    try {
      live = await clientModels(clientKey);
    } catch (e) {
      store.notify(e instanceof Error ? e.message : String(e), true);
    }
  }
  const k = (n: number) => (n >= 1000 ? `${Math.round(n / 1000)}k` : String(n || "—"));
  function addAlias(e: SubmitEvent) {
    e.preventDefault();
    const next: Data = { name: alias.name.trim(), alias: alias.alias.trim() };
    if (alias.fork) next.fork = true;
    if (alias.display.trim()) next["display-name"] = alias.display.trim();
    if (alias.force) next["force-mapping"] = true;
    if (aliases.some((a) => a.alias === next.alias)) return store.notify("That alias already exists.", true);
    store
      .act(() => store.replace(`oauth/model-alias/${channel}`, aliases, [...aliases, next]), "Alias added.")
      .then((ok) => ok && (alias = { name: "", alias: "", fork: false, display: "", force: false }));
  }
  function exclude(e: SubmitEvent) {
    e.preventDefault();
    store
      .act(() => store.replace(`oauth/excluded-models/${channel}`, excluded, [...new Set([...excluded, pattern.trim()])]), "Model excluded.")
      .then((ok) => ok && (pattern = ""));
  }
</script>

<div class="head"><h1>Models</h1></div>
<div class="seg" role="group" aria-label="Channel">
  {#each channels as c}<button aria-pressed={channel === c} onclick={() => (channel = c)}>{label(c)}</button>{/each}
</div>

<Load res={store.config} what="Model settings">
  {#snippet children()}
    <section class="section">
      <div class="section-head"><h2>Aliases</h2><span class="legend">Clients ask for the alias; the upstream receives the model.</span></div>
      {#if aliases.length}
        <ul class="list">
          {#each aliases as a, i}
            <li class="item">
              <code>{a.name}</code><svg class="i" width="14" height="14" aria-hidden="true"><use href="#i-chevron" /></svg><code class="grow">{a.alias}</code>
              {#if a.fork}<span class="legend">keeps original</span>{/if}
              <button
                class="key small quiet danger"
                disabled={store.busy}
                onclick={() => store.act(() => store.replace(`oauth/model-alias/${channel}`, aliases, aliases.filter((_, n) => n !== i)), "Alias removed.")}
                >Remove</button
              >
            </li>
          {/each}
        </ul>
      {:else}<p class="muted">No aliases. Clients use upstream model names.</p>{/if}
      <form class="form" onsubmit={addAlias}>
        <label class="field">Upstream model<input list="defs" required bind:value={alias.name} /></label>
        <label class="field">Alias<input required bind:value={alias.alias} /></label>
        <label class="check"><input type="checkbox" checked={alias.fork} onchange={(e) => (alias.fork = e.currentTarget.checked)} />Keep original</label>
        <button class="key" disabled={store.busy}><svg class="i" aria-hidden="true"><use href="#i-plus" /></svg>Add alias</button>
      </form>
      <details class="fallback"><summary>More alias options</summary>
        <form class="form" onsubmit={addAlias}>
          <label class="field">Upstream model<input list="defs" required bind:value={alias.name} /></label>
          <label class="field">Alias<input required bind:value={alias.alias} /></label>
          <label class="field">Display name<input bind:value={alias.display} placeholder="Shown to clients" /></label>
          <label class="check"><input type="checkbox" checked={alias.force} onchange={(e) => (alias.force = e.currentTarget.checked)} />Always map</label>
          <label class="check"><input type="checkbox" checked={alias.fork} onchange={(e) => (alias.fork = e.currentTarget.checked)} />Keep original</label>
          <button class="key" disabled={store.busy}>Add alias</button>
        </form>
      </details>
      {#if cooling.size}<p class="legend">Cooling now: {[...cooling.keys()].join(", ")}</p>{/if}
    </section>

    <section class="section">
      <div class="section-head"><h2>Excluded</h2><span class="legend">Hidden from listings and refused. Wildcards allowed.</span></div>
      <div class="chips">
        {#each excluded as m, i}<span class="chip"
            >{m}<button
              aria-label={`Allow ${m}`}
              disabled={store.busy}
              onclick={() => store.act(() => store.replace(`oauth/excluded-models/${channel}`, excluded, excluded.filter((_, n) => n !== i)))}
              ><svg class="i" width="12" height="12" aria-hidden="true"><use href="#i-close" /></svg></button
            ></span
          >{:else}<span class="muted">Every model is available.</span>{/each}
      </div>
      <form class="form" onsubmit={exclude}>
        <label class="field">Model or pattern<input required bind:value={pattern} placeholder="*-preview" /></label>
        <button class="key" disabled={store.busy}>Exclude</button>
      </form>
    </section>
  {/snippet}
</Load>

<section class="section">
  <div class="section-head">
    <h2>Catalog</h2>
    <div class="seg" role="group" aria-label="Source">
      <button aria-pressed={view === "catalog"} onclick={() => (view = "catalog")}>Static definitions</button>
      <button aria-pressed={view === "live"} onclick={() => (view = "live")}>Live (/v1/models)</button>
    </div>
    {#if view === "catalog" && catalog?.data}<span class="legend">{catalog.data.length} models</span>{/if}
    {#if view === "live"}<button class="key small" disabled={!clientKey} onclick={loadLive}>Load live models</button>{/if}
  </div>
  {#if view === "live"}
    {#if Array.isArray(live)}
      {#if live.length}
        <ul class="list">
          <li class="item catalog legend" aria-hidden="true"><span>Model</span><span>Status</span><span class="count">Cooling</span><span class="count">Test</span></li>
          {#each live as id (id)}
            <li class="item catalog">
              <code class="ellipsis">{id}</code>
              <span class="row legend"><span class="lamp {cooling.has(id) ? 'warn' : 'ok'}"></span>{cooling.has(id) ? "cooling" : "ready"}</span>
              <span class="num count">{cooling.get(id) || "—"}</span>
              <a class="key small quiet" href="#playground">Test</a>
            </li>
          {/each}
        </ul>
      {:else}<p class="muted">The proxy serves no models yet. Connect an account first.</p>{/if}
    {:else}<p class="muted">{clientKey ? "Load the models this proxy serves to tools with your client key." : "Create a client key to list live models."}</p>{/if}
  {:else}{#if catalog}<Load res={catalog} what="The model catalog">
    {#snippet children(list)}
      {#if list.length}
        <ul class="list">
          <li class="item catalog legend" aria-hidden="true"><span>Model</span><span>Name</span><span class="count">Context</span><span class="count">Output</span></li>
          {#each list as m (m.id)}
            <li class="item catalog">
              <code class="ellipsis">{m.id}</code><span class="ellipsis">{m.display_name || ""}</span>
              <span class="num count">{k(m.context_length)}</span><span class="num count">{k(m.max_completion_tokens)}</span>
            </li>
          {/each}
        </ul>
        <datalist id="defs">{#each list as m}<option value={m.id}></option>{/each}</datalist>
      {:else}<p class="muted">No static definitions for {label(channel)}.</p>{/if}
    {/snippet}
  </Load>{/if}{/if}
</section>
