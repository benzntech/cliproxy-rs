<script lang="ts">
  import { store, every } from "../store.svelte";
  import { missing, text, testChat } from "../api";
  import { readPath, label, mask, sum, findRouterPlugin, PROVIDER_PRESETS, PRESET_CATEGORIES, type Data, type Buckets, type ProviderPreset } from "../core";
  import Grille from "../Grille.svelte";
  import Load from "../Load.svelte";

  if (!store.plugins.data) store.plugins.load();

  const families = ["claude", "codex", "gemini", "vertex", "openai-compatibility", "interactions", "xai", "meta"];
  let family = $state("claude"),
    reveal = $state(false);
  const blank = { name: "", url: "", key: "", model: "", alias: "" };
  let form = $state({ ...blank });
  let addTo = $state<{ idx: number; key: string; weight: number; model: string; alias: string } | null>(null);
  let presetCat = $state("All");
  let presetQ = $state("");
  let testing = $state<Record<number, string>>({});
  const clientKey = $derived((readPath(store.config.data || {}, "access/api-keys", []) as string[]).filter(Boolean)[0] || "");
  const presets = $derived(
    PROVIDER_PRESETS.filter((p) => (presetCat === "All" || p.category === presetCat) && (!presetQ.trim() || `${p.label} ${p.url}`.toLowerCase().includes(presetQ.trim().toLowerCase()))),
  );
  function applyPreset(p: ProviderPreset) {
    form = { ...form, name: p.name, url: p.url, model: p.model, alias: p.alias };
  }
  /** Sends one tiny chat through this group, as a tool would, and reports latency. */
  async function testGroup(i: number, g: Data) {
    const model = g.models?.[0]?.alias || g.models?.[0]?.name || "";
    if (!clientKey || !model) return store.notify(!clientKey ? "Create a client key first." : "Add a model to this group first.", true);
    testing = { ...testing, [i]: "Testing…" };
    try {
      const r = await testChat(clientKey, model, "Reply with OK.");
      testing = { ...testing, [i]: `${r.ms} ms · ${r.model}` };
    } catch (e) {
      testing = { ...testing, [i]: `Failed: ${e instanceof Error ? e.message : e}` };
    }
  }
  function addKeyToGroup(e: SubmitEvent) {
    e.preventDefault();
    if (!addTo || !addTo.key.trim()) return;
    const { idx, key, weight } = addTo;
    write(
      groups.map((x, n) => (n === idx ? { ...x, keys: [...(x.keys || []), { "api-key": key.trim(), weight: Number(weight) || 1 }] } : x)),
      "Key added.",
    ).then((ok) => ok && (addTo = null));
  }
  function addModelToGroup(e: SubmitEvent) {
    e.preventDefault();
    if (!addTo || !addTo.model.trim()) return;
    const { idx, model, alias } = addTo;
    const m = model.trim();
    write(
      groups.map((x, n) => (n === idx ? { ...x, models: [...(x.models || []), { name: m, alias: alias.trim() || m }] } : x)),
      "Model added.",
    ).then((ok) => ok && (addTo = null));
  }
  /** Sets one advanced group field from a text input; an emptied field removes the key. */
  function setField(i: number, key: string, value: string | boolean, numeric = false) {
    const v = typeof value === "boolean" ? value : value.trim();
    write(
      groups.map((x, n) => {
        if (n !== i) return x;
        const copy = { ...x };
        if (v === "") delete copy[key];
        else copy[key] = numeric ? Number(v) : v;
        return copy;
      }),
      "Saved.",
    );
  }
  function setExcluded(i: number, value: string) {
    const list = value.split(",").map((s) => s.trim()).filter(Boolean);
    write(
      groups.map((x, n) => {
        if (n !== i) return x;
        const copy = { ...x };
        if (list.length) copy["excluded-models"] = list;
        else delete copy["excluded-models"];
        return copy;
      }),
      "Saved.",
    );
  }
  const router = $derived(findRouterPlugin(store.plugins.data || [], store.config.data || {}));
  const combos = $derived((readPath(store.config.data || {}, `${router.rawPath}/combos`, []) as Data[]).length);
  const usage = store.apiUsage;
  usage.load();
  $effect(() => every(15_000, () => usage.load(true)));
  const groups = $derived(readPath(store.config.data || {}, `api-keys/${family}`, []) as Data[]);
  const compat = $derived(family === "openai-compatibility");
  /** Usage is keyed by provider (or compat group name) and "base-url|api-key". */
  function traffic(group: Data, k: Data): Buckets | null {
    const byKey = usage.data?.[compat ? String(group.name || "").toLowerCase() : family];
    const hit = byKey?.[`${group["base-url"] || ""}|${k["api-key"]}`];
    if (!hit) return null;
    const rows: Data[] = hit.recent_requests || [];
    return { total: rows.map((b) => (b.success || 0) + (b.failed || 0)), failed: rows.map((b) => b.failed || 0) };
  }
  const max = $derived(
    Math.max(1, ...groups.flatMap((g) => (g.keys || []).flatMap((k: Data) => traffic(g, k)?.total || []))),
  );
  const write = (next: Data[], done: string) => store.act(() => store.replace(`api-keys/${family}`, groups, next), done);
  function add(e: SubmitEvent) {
    e.preventDefault();
    const group: Data = { name: form.name.trim(), keys: [{ "api-key": form.key.trim() }] };
    if (form.url.trim()) group["base-url"] = form.url.trim();
    // A compatible endpoint serves only the models listed on it.
    const model = form.model.trim();
    if (compat && model) group.models = [{ name: model, alias: form.alias.trim() || model }];
    write([...groups, group], "Group added.").then((ok) => ok && (form = { ...blank }));
  }
</script>

<div class="head">
  <h1>Provider keys</h1>
  {#if groups.length}<button class="key quiet" aria-pressed={reveal} onclick={() => (reveal = !reveal)}
      >{reveal ? "Hide keys" : "Show keys"}</button
    >{/if}
  <a class="key" href="#routing">Routing & combos{#if combos} ({combos}){/if}</a>
  <a class="key" href="#config"><svg class="i" aria-hidden="true"><use href="#i-edit" /></svg>Edit in Configuration</a>
</div>

<div class="seg" role="group" aria-label="Provider">
  {#each families as f}<button aria-pressed={family === f} onclick={() => (family = f)}
      >{label(f)}<b>{readPath(store.config.data || {}, `api-keys/${f}`, []).length || ""}</b></button
    >{/each}
</div>

  <Load res={store.config} what="Providers">
    {#snippet children()}
      {#if groups.length}
        <ul class="list groups">
          {#each groups as g, i (i)}
            <li class="stack">
              <div class="section-head">
                <h2>{g.name || `Group ${i + 1}`}</h2>
                {#if g.disabled}<span class="row legend"><span class="lamp off"></span>Disabled</span>{/if}
                {#if compat}<button class="key small" disabled={store.busy} onclick={() => write(groups.map((x, n) => (n === i ? { ...x, disabled: !x.disabled } : x)), g.disabled ? "Group enabled." : "Group disabled.")}
                    >{g.disabled ? "Enable" : "Disable"}</button
                  >{/if}
                <button class="key small" disabled={store.busy} onclick={() => (addTo = addTo?.idx === i ? null : { idx: i, key: "", weight: 1, model: "", alias: "" })}>{addTo?.idx === i ? "Close" : "+ Key / Model"}</button>
                <button class="key small" disabled={!clientKey} title={clientKey ? "Send one tiny chat through this group" : "Create a client key first"} onclick={() => testGroup(i, g)}>Test</button>
                {#if testing[i]}<span class="legend">{testing[i]}</span>{/if}
                <button
                  class="key small quiet danger"
                  disabled={store.busy}
                  onclick={() => confirm(`Delete group ${g.name || i + 1} and its keys?`) && write(groups.filter((_, n) => n !== i), "Group deleted.")}
                  >Delete</button
                >
              </div>
              <p class="legend mono">{g["base-url"] || "Provider default endpoint"}</p>
              {#if g.excluded_models?.length}<p class="legend">Excluded: {g.excluded_models.join(", ")}</p>{/if}
              {#each g.keys || [] as k, ki}
                {@const t = traffic(g, k)}
                <div class="item key-row">
                  <code class="grow ellipsis">{reveal ? k["api-key"] : mask(String(k["api-key"] || ""))}</code>
                  <span class="legend">weight {k.weight ?? 1}</span>
                  {#if t}<Grille data={t} {max} /><span class="num count">{sum(t.total).toLocaleString()}</span>{/if}
                  {#if (g.keys || []).length > 1}<button class="key small quiet danger" disabled={store.busy} onclick={() => write(groups.map((x, n) => (n === i ? { ...x, keys: x.keys.filter((_: Data, j: number) => j !== ki) } : x)), "Key removed.")}>Remove</button>{/if}
                </div>
              {/each}
              {#if g.models?.length}<div class="chips">
                  {#each g.models as m, mi}<span class="chip">{m.name}{m.alias && m.alias !== m.name ? ` → ${m.alias}` : ""}<button type="button" aria-label="Remove model" disabled={store.busy} onclick={() => write(groups.map((x, n) => (n === i ? { ...x, models: x.models.filter((_: Data, j: number) => j !== mi) } : x)), "Model removed.")}>×</button></span>{/each}
                </div>{/if}
              {#if addTo?.idx === i}
                <form class="form" onsubmit={addKeyToGroup}>
                  <label class="field">New API key<input type="password" autocomplete="off" required bind:value={addTo.key} /></label>
                  <label class="field">Weight<input type="number" min="1" bind:value={addTo.weight} /></label>
                  <button class="key small" disabled={store.busy}>Add key</button>
                </form>
                {#if compat}
                  <form class="form" onsubmit={addModelToGroup}>
                    <label class="field">Model<input required bind:value={addTo.model} placeholder="Name at the provider" /></label>
                    <label class="field">Alias<input bind:value={addTo.alias} placeholder="Same as model" /></label>
                    <button class="key small" disabled={store.busy}>Add model</button>
                  </form>
                {/if}
                <details class="fallback">
                  <summary>Advanced settings</summary>
                  <div class="form">
                    <label class="field">Priority<input type="number" value={g.priority ?? ""} placeholder="default" onchange={(e) => setField(i, "priority", e.currentTarget.value, true)} /></label>
                    <label class="field">Prefix<input value={g.prefix ?? ""} placeholder="model prefix" onchange={(e) => setField(i, "prefix", e.currentTarget.value)} /></label>
                    <label class="field">Proxy URL<input value={g["proxy-url"] ?? ""} placeholder="http://proxy:8080" onchange={(e) => setField(i, "proxy-url", e.currentTarget.value)} /></label>
                    <label class="field">Retries<input type="number" min="0" value={g.request_retry ?? ""} placeholder="global" onchange={(e) => setField(i, "request_retry", e.currentTarget.value, true)} /></label>
                    <label class="field">Excluded models<input value={(g["excluded-models"] || []).join(", ")} placeholder="*-preview, model-x" onchange={(e) => setExcluded(i, e.currentTarget.value)} /></label>
                  </div>
                  <label class="check"><input type="checkbox" checked={g["disable-cooling"] === true} onchange={(e) => setField(i, "disable-cooling", e.currentTarget.checked)} />Disable cooling</label>
                  {#if compat}<label class="check"><input type="checkbox" checked={g["support-prompt-cache-key"] === true} onchange={(e) => setField(i, "support-prompt-cache-key", e.currentTarget.checked)} />Support prompt cache key</label>{/if}
                </details>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <div class="state">
          <div class="row"><span class="lamp off"></span>No {label(family)} API keys</div>
          <p>
            API keys from the provider’s developer platform, billed per request. A group is one endpoint with one or more keys,
            used in turn by weight.
          </p>
        </div>
      {/if}
      {#if usage.error}<p class="note"><span class="lamp {missing(usage.error) ? 'off' : 'bad'}"></span>{missing(usage.error) ? "Per-key traffic is not reported by this server." : text(usage.error)}</p>{/if}
      {#if compat}
        <div class="stack">
          <div class="row">
            <label class="search grow"><svg class="i" aria-hidden="true"><use href="#i-search" /></svg><span class="sr">Find a provider</span><input bind:value={presetQ} placeholder="Find a provider…" /></label>
            {#each ["All", ...PRESET_CATEGORIES] as c}<button type="button" class="key small {presetCat === c ? 'primary' : ''}" onclick={() => (presetCat = c)}>{c}</button>{/each}
          </div>
          <div class="row">
            {#each presets as p (p.id)}
              <button type="button" class="key small" title={p.url} onclick={() => applyPreset(p)}>{p.label}</button>
            {:else}<span class="legend">No presets match.</span>{/each}
          </div>
        </div>
      {/if}
      <form class="form" onsubmit={add}>
        <label class="field">Group name<input required bind:value={form.name} /></label>
        <label class="field"
          >Base URL<input type="url" required={compat} bind:value={form.url} placeholder={compat ? "https://…/v1" : "Provider default"} /></label
        >
        <label class="field">API key<input type="password" autocomplete="off" required bind:value={form.key} /></label>
        {#if compat}<label class="field">Model<input required pattern={"\\s*\\S.*"} bind:value={form.model} placeholder="Name at the provider" /></label>
          <label class="field">Alias<input bind:value={form.alias} placeholder="Same as model" /></label>{/if}
        <button class="key primary" disabled={store.busy}><svg class="i" aria-hidden="true"><use href="#i-plus" /></svg>Add group</button>
      </form>
    {/snippet}
  </Load>

