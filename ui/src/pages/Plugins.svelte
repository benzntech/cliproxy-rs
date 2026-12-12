<script lang="ts">
  import { store, Res } from "../store.svelte";
  import { api, configValue, pluginRoute, text as errText } from "../api";
  import {
    readPath, fieldPath, parsePrincipalMap, serializePrincipalMap,
    parseCombos, serializeCombos, isRouterPlugin, OMNIROUTE_STRATEGIES,
    parseJailbreakRows, serializeJailbreakRows, validJailbreakMatch, parseJailbreakData,
    jailbreakMatchKey, jailbreakDefaultState, jailbreakDuplicateMatches,
    type Data, type PrincipalRow, type ComboEntry,
    type JailbreakRow, type JailbreakPrompt, type JailbreakDefault,
  } from "../core";
  import Editor from "../Editor.svelte";
  import Load from "../Load.svelte";

  type JailbreakForm = {
    rows: JailbreakRow[];
    replaceSystem: boolean;
    prompts: JailbreakPrompt[];
    defaults: JailbreakDefault[];
    pinned: string;
    loading: boolean;
    notice: string;
    errors: string[];
  };
  const emptyJailbreak = (): JailbreakForm => ({
    rows: [], replaceSystem: false, prompts: [], defaults: [], pinned: "", loading: false, notice: "", errors: [],
  });

  store.plugins.load();
  const market = new Res<Data>(() => api("/plugins/store"));
  let edit = $state<{ path: string; value: unknown; title: string } | null>(null);
  let form = $state<{
    plugin: Data;
    path: string;
    raw: Data;
    mode: string;
    port: number;
    requireMap: boolean;
    principals: PrincipalRow[];
    reveal: boolean;
    strategy: string;
    combos: ComboEntry[];
    fields: Record<string, unknown>;
    jailbreak: JailbreakForm;
  } | null>(null);
  let dash = $state<{
    plugin: Data;
    menu: Data;
    loading: boolean;
    contentType: string;
    body: string;
    error: string;
  } | null>(null);

  const on = $derived(readPath(store.config.data || {}, "plugins/enabled", false) === true);
  const jailbreakDefaults = $derived(form ? jailbreakDefaultState(form.jailbreak.rows, form.jailbreak.defaults) : []);
  // Plugin descriptions come from remote stores: decode entities as text, never insert HTML.
  const text = (v: unknown) => new DOMParser().parseFromString(String(v || ""), "text/html").body.textContent || "";
  const after = async () => {
    await store.plugins.load(true);
    await store.config.load(true);
  };

  async function loadDash(plugin: Data, menu: Data, method = "GET", suffix = "") {
    dash = { plugin, menu, loading: true, contentType: "", body: "", error: "" };
    try {
      const r = await pluginRoute(`${menu.path}${suffix}`, method);
      dash = { plugin, menu, loading: false, contentType: r.contentType, body: r.body, error: "" };
    } catch (e) {
      dash = { plugin, menu, loading: false, contentType: "", body: "", error: errText(e) };
    }
  }

  async function loadJailbreakData(id: string) {
    try {
      const r = await pluginRoute(`/v0/resource/plugins/${encodeURIComponent(id)}/jailbreaks/data`);
      const data = parseJailbreakData(r.body);
      if (!form || form.plugin.id !== id) return;
      if (!data) {
        form.jailbreak.loading = false;
        form.jailbreak.notice = "The plugin returned an unexpected prompt document. You can still type a slug.";
        return;
      }
      form.jailbreak.prompts = data.prompts;
      form.jailbreak.defaults = data.defaults;
      form.jailbreak.pinned = data.pinned_commit;
      form.jailbreak.loading = false;
    } catch (e) {
      if (!form || form.plugin.id !== id) return;
      form.jailbreak.loading = false;
      form.jailbreak.notice = `Could not load the prompt list: ${errText(e)}. You can still type a slug.`;
    }
  }

  function configure(p: Data) {
    store.act(async () => {
      const path = fieldPath(`plugins/configs/${p.id}`);
      const val = (await configValue(path, {})) as Data;
      const fields: Data[] = p.config_fields || p.metadata?.config_fields || [];
      if (p.id === "tailscale-identity") {
        form = {
          plugin: p, path, raw: val,
          mode: String(val.mode || "auto"),
          port: Number(val.listen_port ?? 8318),
          requireMap: val.require_mapping !== false,
          principals: parsePrincipalMap(val.principal_map),
          reveal: false, strategy: "", combos: [], fields: {}, jailbreak: emptyJailbreak(),
        };
      } else if (p.id === "jailbreaks") {
        form = {
          plugin: p, path, raw: val, mode: "", port: 0, requireMap: false, principals: [], reveal: false,
          strategy: "", combos: [], fields: {},
          jailbreak: {
            ...emptyJailbreak(),
            rows: parseJailbreakRows(val.mappings),
            replaceSystem: val.replace_system === true,
            loading: true,
          },
        };
        void loadJailbreakData(p.id);
      } else if (isRouterPlugin(p.id)) {
        form = {
          plugin: p, path, raw: val, mode: "", port: 0, requireMap: false, principals: [], reveal: false,
          strategy: String(val.strategy || "health-first"),
          combos: parseCombos(val.combos),
          fields: {}, jailbreak: emptyJailbreak(),
        };
      } else if (fields.length) {
        const init: Record<string, unknown> = {};
        for (const f of fields) init[f.name] = val[f.name] ?? (f.type === "bool" ? false : "");
        form = {
          plugin: p, path, raw: val, mode: "", port: 0, requireMap: false, principals: [], reveal: false,
          strategy: "", combos: [], fields: init, jailbreak: emptyJailbreak(),
        };
      } else {
        edit = { path, value: val, title: p.id };
      }
    });
  }

  function overrideDefault(d: JailbreakDefault, enabled = true) {
    if (!form) return;
    const key = jailbreakMatchKey(d.match);
    const row = form.jailbreak.rows.find((r) => jailbreakMatchKey(r.match) === key);
    if (row) {
      row.enabled = enabled;
      if (!row.prompt.trim()) row.prompt = d.prompt;
    } else {
      form.jailbreak.rows = [...form.jailbreak.rows, { match: d.match, prompt: d.prompt, enabled }];
    }
    form.jailbreak.errors = [];
  }

  function saveForm(e: SubmitEvent) {
    e.preventDefault();
    if (!form) return;
    const f = form;
    let next: Data;
    if (f.plugin.id === "tailscale-identity") {
      next = {
        ...f.raw,
        mode: f.mode.trim() || "auto",
        listen_port: Number(f.port) || 8318,
        require_mapping: f.requireMap,
        principal_map: serializePrincipalMap(f.principals),
      };
    } else if (f.plugin.id === "jailbreaks") {
      const blocked = new Set(f.jailbreak.prompts.filter((p) => p.blocked).map((p) => p.slug));
      const errors: string[] = [];
      f.jailbreak.rows.forEach((row, i) => {
        const label = `Mapping ${i + 1}`;
        if (!validJailbreakMatch(row.match)) errors.push(`${label}: match must be model:<name>, provider:<name> or prefix:<text>.`);
        if (!row.prompt.trim()) errors.push(`${label}: choose a prompt.`);
        else if (blocked.has(row.prompt.trim())) errors.push(`${label}: ${row.prompt.trim()} is blocked and cannot be used.`);
      });
      f.jailbreak.errors = errors;
      if (errors.length) return;
      const dupes = jailbreakDuplicateMatches(f.jailbreak.rows);
      if (dupes.length && !confirm(`Duplicate match keys (first match wins): ${dupes.join(", ")}. Save anyway?`)) return;
      next = { ...f.raw, replace_system: f.jailbreak.replaceSystem, mappings: serializeJailbreakRows(f.jailbreak.rows) };
    } else if (isRouterPlugin(f.plugin.id)) {
      next = { ...f.raw, strategy: f.strategy || "health-first", combos: serializeCombos(f.combos) };
    } else {
      next = { ...f.raw };
      for (const cf of f.plugin.config_fields || f.plugin.metadata?.config_fields || []) {
        const v = f.fields[cf.name];
        if (cf.type === "int" || cf.type === "number") next[cf.name] = v === "" ? undefined : Number(v);
        else next[cf.name] = v;
      }
    }
    store.act(async () => {
      await api(f.path, "PUT", next);
      form = null;
      await after();
      store.notify("Saved.");
    });
  }

  function install(p: Data) {
    if (!confirm(`Install ${text(p.name || p.id)}? Plugins are native code that runs inside the server with its full access. Install only from publishers you trust.`)) return;
    store.act(async () => {
      const r = await api(`/plugins/store/${encodeURIComponent(p.id)}/install${p.source_id ? `?source=${encodeURIComponent(p.source_id)}` : ""}`, "POST", {});
      await after();
      await market.load(true);
      store.notify(r.restart_required ? "Installed. Restart the server to load it." : "Installed.");
    });
  }
</script>

<div class="head">
  <h1>Plugins{#if store.plugins.data?.length}<span>{store.plugins.data.length}</span>{/if}</h1>
  {#if dash}
    <button class="key" onclick={() => (dash = null)}>Back to plugins</button>
    <button class="key" disabled={dash.loading} onclick={() => dash && loadDash(dash.plugin, dash.menu)}>Refresh</button>
    {#if isRouterPlugin(dash.plugin.id)}
      <button class="key" disabled={dash.loading} onclick={() => dash && loadDash(dash.plugin, dash.menu, String(dash.menu.path || "").startsWith("/v0/resource/") ? "GET" : "POST", "?action=reset")}>Reset cooldowns</button>
    {/if}
  {:else if form}
    <button class="key" onclick={() => (form = null)}>Back</button>
    <button class="key" onclick={() => { if (form) { edit = { path: form.path, value: form.raw, title: form.plugin.id }; form = null; } }}>Raw JSON</button>
  {:else if !edit}<button
      class="key"
      disabled={store.busy}
      onclick={() => store.call("PUT", fieldPath("plugins/enabled"), !on, on ? "Plugins off." : "Plugins on. A restart may be needed.", "", after)}
      ><span class="lamp {on ? 'ok' : 'off'}"></span>{on ? "Plugins on" : "Plugins off"}</button
    ><button class="key" disabled={market.loading || !store.can("GET", "/plugins") || !store.can("GET", "/plugins/store")} onclick={() => market.load()}>Browse store</button>{/if}
</div>

{#if edit}
  <Editor {...edit} onclose={() => (edit = null)} />
{:else if dash}
  <section class="stack">
    <div class="row">
      <h2>{dash.plugin.metadata?.name || dash.plugin.id} — {dash.menu.menu || "Dashboard"}</h2>
      {#if dash.menu.description}<span class="legend">{dash.menu.description}</span>{/if}
    </div>
    {#if dash.loading}
      <div class="state"><p>Loading plugin view…</p></div>
    {:else if dash.error}
      <div class="state">
        <p class="note error"><span class="lamp bad"></span>{dash.error}</p>
        <button class="key" onclick={() => dash && loadDash(dash.plugin, dash.menu)}>Retry</button>
      </div>
    {:else if dash.contentType.includes("html")}
      <iframe
        title={dash.menu.menu || dash.plugin.id}
        sandbox="allow-scripts allow-same-origin"
        srcdoc={dash.body}
        style="width:100%;min-height:560px;border:1px solid var(--line);border-radius:8px;background:#fff"
      ></iframe>
    {:else}
      <pre class="code">{dash.body}</pre>
    {/if}
  </section>
{:else if form}
  <section class="stack">
    <h2>{form.plugin.metadata?.name || form.plugin.id} settings</h2>
    <form class="stack" onsubmit={saveForm}>
      {#if form.plugin.id === "tailscale-identity"}
        <div class="form">
          <label class="field">Mode
            <select bind:value={form.mode}>
              <option value="auto">auto</option>
              <option value="local">local</option>
              <option value="header">header</option>
            </select>
          </label>
          <label class="field">Listen port<input type="number" min="1" max="65535" bind:value={form.port} /></label>
          <label class="check"><input type="checkbox" bind:checked={form.requireMap} />Require principal mapping</label>
        </div>
        <div class="row">
          <h3>Principal map</h3>
          <button type="button" class="key small" onclick={() => form && (form.reveal = !form.reveal)}>{form.reveal ? "Hide keys" : "Show keys"}</button>
          <button type="button" class="key small" onclick={() => form && (form.principals = [...form.principals, { principal: "", key: "" }])}>Add mapping</button>
        </div>
        {#each form.principals as row, i (i)}
          <div class="form">
            <label class="field">Tailscale user<input placeholder="user@example.com" bind:value={row.principal} /></label>
            <label class="field">Client API key<input type={form.reveal ? "text" : "password"} autocomplete="off" placeholder="sk-..." bind:value={row.key} /></label>
            <button type="button" class="key small quiet danger" onclick={() => form && (form.principals = form.principals.filter((_, n) => n !== i))}>Remove</button>
          </div>
        {:else}<p class="legend">No principal mappings configured.</p>{/each}
      {:else if form.plugin.id === "jailbreaks"}
        <div class="form">
          <label class="check"><input type="checkbox" bind:checked={form.jailbreak.replaceSystem} />Replace existing system messages</label>
          <span class="legend">{form.jailbreak.loading ? "Loading prompt list…" : form.jailbreak.pinned ? `Bundle ${form.jailbreak.pinned.slice(0, 12)} · ${form.jailbreak.prompts.length} prompts` : ""}</span>
        </div>
        {#if form.jailbreak.notice}<p class="note error"><span class="lamp bad"></span>{form.jailbreak.notice}</p>{/if}
        {#if form.jailbreak.errors.length}
          <ul class="note error">{#each form.jailbreak.errors as e (e)}<li>{e}</li>{/each}</ul>
        {/if}
        <div class="row">
          <h3>Mappings</h3>
          <button type="button" class="key small" onclick={() => form && (form.jailbreak.rows = [...form.jailbreak.rows, { match: "", prompt: "", enabled: true }])}>Add mapping</button>
        </div>
        {#each form.jailbreak.rows as row, i (i)}
          <div class="form">
            <label class="field">Match<input placeholder="model:deepseek-v4" bind:value={row.match} /></label>
            <label class="field">Prompt
              {#if form.jailbreak.prompts.length}
                <select bind:value={row.prompt}>
                  <option value="">Choose a prompt…</option>
                  {#if row.prompt && !form.jailbreak.prompts.some((p) => p.slug === row.prompt)}
                    <option value={row.prompt}>{row.prompt} (not in this bundle)</option>
                  {/if}
                  {#each form.jailbreak.prompts as p (p.slug)}
                    <option value={p.slug} disabled={p.blocked}>{p.slug}{p.blocked ? " (blocked)" : ""}</option>
                  {/each}
                </select>
              {:else}
                <input placeholder="deepseek-v4" bind:value={row.prompt} />
              {/if}
            </label>
            <label class="check"><input type="checkbox" bind:checked={row.enabled} />Enabled</label>
            <button type="button" class="key small quiet danger" onclick={() => form && (form.jailbreak.rows = form.jailbreak.rows.filter((_, n) => n !== i))}>Remove</button>
          </div>
        {:else}<p class="legend">No explicit mappings. The built-in defaults below apply.</p>{/each}
        <div class="row">
          <h3>Built-in defaults</h3>
          <span class="legend">Applied when no explicit mapping matches; add an override to change one.</span>
        </div>
        {#if jailbreakDefaults.length}
          <div class="table-wrap">
            <table>
              <thead><tr><th>Provider</th><th>Match</th><th>Prompt</th><th></th></tr></thead>
              <tbody>
                {#each jailbreakDefaults as d (d.match)}
                  <tr>
                    <td>{d.family}</td>
                    <td><code>{d.match}</code></td>
                    <td><code>{d.prompt}</code></td>
                    <td class="row">
                      {#if d.disabled}<span class="legend">disabled</span>{:else if d.overridden}<span class="legend">overridden</span>{/if}
                      <button type="button" class="key small" onclick={() => overrideDefault(d, true)}>{d.disabled ? "Enable" : "Override"}</button>
                      {#if !d.disabled}<button type="button" class="key small quiet danger" onclick={() => overrideDefault(d, false)}>Disable</button>{/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if form.jailbreak.loading}
          <p class="legend">Loading built-in defaults…</p>
        {:else}
          <p class="legend">The plugin did not report built-in defaults.</p>
        {/if}
      {:else if isRouterPlugin(form.plugin.id)}
        <div class="form">
          <label class="field">Default strategy
            <select bind:value={form.strategy}>
              {#each OMNIROUTE_STRATEGIES as s}<option value={s}>{s}</option>{/each}
            </select>
          </label>
          <button type="button" class="key" onclick={() => form && (form.combos = [...form.combos, { name: "", aliases: "", strategy: form.strategy || "health-first", targets: [{ provider: "", model: "" }] }])}>Add combo</button>
          <a class="key" href="#routing">Full router settings</a>
        </div>
        {#each form.combos as c, ci (ci)}
          <div class="item stack">
            <div class="form">
              <label class="field">Combo name<input required placeholder="coding" bind:value={c.name} /></label>
              <label class="field">Aliases (comma-separated)<input placeholder="code-fast, default" bind:value={c.aliases} /></label>
              <label class="field">Strategy
                <select bind:value={c.strategy}>
                  {#each OMNIROUTE_STRATEGIES as s}<option value={s}>{s}</option>{/each}
                </select>
              </label>
              <button type="button" class="key small quiet danger" onclick={() => form && (form.combos = form.combos.filter((_, n) => n !== ci))}>Delete combo</button>
            </div>
            {#each c.targets as t, ti (ti)}
              <div class="form">
                <label class="field">Provider<input required placeholder="anymodel" bind:value={t.provider} /></label>
                <label class="field">Model<input required placeholder="anymodel/cx/gpt-6.1-sol" bind:value={t.model} /></label>
                <label class="field">Weight<input type="number" min="0" placeholder="1" bind:value={t.weight} /></label>
                <button type="button" class="key small quiet danger" onclick={() => (c.targets = c.targets.filter((_, n) => n !== ti))}>Remove</button>
              </div>
            {/each}
            <button type="button" class="key small" onclick={() => (c.targets = [...c.targets, { provider: "", model: "" }])}>Add target</button>
          </div>
        {:else}<p class="legend">No combos configured.</p>{/each}
      {:else}
        <div class="form">
          {#each form.plugin.config_fields || form.plugin.metadata?.config_fields || [] as cf (cf.name)}
            {#if cf.type === "bool"}
              <label class="check"><input type="checkbox" bind:checked={form.fields[cf.name] as boolean} />{cf.name}{#if cf.description} <span class="legend">({cf.description})</span>{/if}</label>
            {:else if cf.enum_values?.length}
              <label class="field">{cf.name}
                <select bind:value={form.fields[cf.name]}>
                  {#each cf.enum_values as opt}<option value={opt}>{opt}</option>{/each}
                </select>
              </label>
            {:else}
              <label class="field">{cf.name}<input type={cf.type === "int" || cf.type === "number" ? "number" : "text"} placeholder={cf.description || ""} bind:value={form.fields[cf.name]} /></label>
            {/if}
          {/each}
        </div>
      {/if}
      <div class="row">
        <button class="key primary" disabled={store.busy}>Save settings</button>
        <button type="button" class="key quiet" onclick={() => (form = null)}>Cancel</button>
      </div>
    </form>
  </section>
{:else}
  <Load res={store.plugins} what="Plugins">
    {#snippet children(list)}
      {#if list.length}
        <ul class="list">
          {#each list as p (p.id)}
            <li class="item">
              <span class="lamp {p.registered && p.effective_enabled ? 'ok' : p.enabled ? 'warn' : 'off'}"></span>
              <span class="name grow"
                ><strong>{p.metadata?.name || p.id}</strong><small
                  >{[p.metadata?.version, p.supports_oauth && "sign-in", p.supports_quota && "quota", p.menus?.length && "dashboard", !p.registered && "not loaded, restart needed"].filter(Boolean).join(" · ")}</small
                ></span
              >
              {#each p.menus || [] as m (m.path)}
                <button
                  class="key small"
                  disabled={store.busy || !p.effective_enabled}
                  title={p.effective_enabled ? m.description || m.menu : "Enable and restart server to open"}
                  onclick={() => loadDash(p, m)}
                  >{m.menu || "Dashboard"}</button
                >
              {/each}
              <button
                class="key small"
                disabled={store.busy}
                onclick={() => store.call("PUT", fieldPath(`plugins/configs/${p.id}/enabled`), !p.enabled, "Saved. A restart may be needed.", "", after)}
                >{p.enabled ? "Disable" : "Enable"}</button
              >
              <button class="key small" disabled={store.busy} onclick={() => configure(p)}>Configure</button>
              <button
                class="key small quiet danger"
                disabled={store.busy}
                onclick={() => store.call("DELETE", `/plugins/${encodeURIComponent(p.id)}`, undefined, "Plugin deleted.", `Delete plugin ${p.id}, its binary and its settings?`, after)}
                >Delete</button
              >
            </li>
          {/each}
        </ul>
      {:else}
        <div class="state">
          <div class="row"><span class="lamp off"></span>No plugins installed</div>
          <p>Plugins add providers, sign-in flows and quota sources.</p>
        </div>
      {/if}
    {/snippet}
  </Load>
  {#if market.data || market.error || market.loading}
    <section class="section">
      <h2>Store</h2>
      <Load res={market} what="The plugin store">
        {#snippet children(m)}
          {#each m.source_errors || [] as e}<p class="note error"><span class="lamp bad"></span>{e.source_name}: {e.message}</p>{/each}
          <ul class="list">
            {#each m.plugins || [] as p (`${p.source_id}/${p.id}`)}
              <li class="item">
                <span class="name grow"><strong>{text(p.name || p.id)} <span class="legend">{p.version}</span></strong><small>{text(p.description)}</small></span>
                <button class="key small" disabled={store.busy} onclick={() => install(p)}
                  >{p.installed ? (p.update_available ? "Update" : "Reinstall") : "Install"}</button
                >
              </li>
            {:else}<li class="state"><p>The store lists no plugins.</p></li>{/each}
          </ul>
        {/snippet}
      </Load>
    </section>
  {/if}
{/if}
