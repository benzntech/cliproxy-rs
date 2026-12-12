<script lang="ts">
  import { store, every } from "../store.svelte";
  import { api, configValue, download, pluginRoute, testChat, text } from "../api";
  import {
    readPath, parseCombos, serializeCombos, moveItem, parseOmniRouteHTML,
    parseOmniRouteSettings, serializeOmniRouteSettings, targetSuggestions, filterHealth,
    findRouterPlugin, mergeModelStats, simulateRoute, OMNIROUTE_STRATEGIES, strategy, credState, credName, provider, label,
    type Data, type ComboEntry, type OmniRouteSnapshot, type OmniRouteSettings,
  } from "../core";
  import Load from "../Load.svelte";

  if (!store.plugins.data) store.plugins.load();
  const router = $derived(findRouterPlugin(store.plugins.data || [], store.config.data || {}));
  const active = $derived(router.active);
  const cfgPath = $derived(router.cfgPath);
  const routingCfg = $derived(readPath(store.config.data || {}, "routing", {}) as Data);
  const strat = $derived(strategy(routingCfg.strategy, store.kind === "rust"));
  const sug = $derived(targetSuggestions(store.config.data || {}));
  const clientKeys = $derived((readPath(store.config.data || {}, "access/api-keys", []) as string[]).filter(Boolean));

  let snap = $state.raw<OmniRouteSnapshot | null>(null);
  let snapErr = $state("");
  let loading = $state(false);
  let editing = $state(false);
  let draftCfg = $state<OmniRouteSettings>(parseOmniRouteSettings());
  let draftCombos = $state<ComboEntry[]>([]);

  let healthQ = $state("");
  let healthStatus = $state("all");
  let probe = $state({ open: false, model: "", key: "", prompt: "Reply with OK.", running: false, res: "", err: "" });

  const savedCombos = $derived(parseCombos(readPath(store.config.data || {}, `${router.rawPath}/combos`, [])));
  const creds = $derived((store.creds.data || []).map((a) => ({ a, s: credState(a) })));
  const modelsSorted = $derived(mergeModelStats(snap, store.creds.data || []));
  const modelsFiltered = $derived(filterHealth(modelsSorted, healthQ, healthStatus, (r) => r.model));
  const credsFiltered = $derived(
    filterHealth(
      [...(snap?.credentials || [])].sort((a, b) => Number(b.requests.replaceAll(",", "")) - Number(a.requests.replaceAll(",", ""))),
      healthQ,
      healthStatus,
      (r) => r.authId,
    ),
  );
  const probeChoices = $derived([...new Set([...savedCombos.map((c) => c.name), ...modelsSorted.map((m) => m.model), ...sug.models])]);

  async function refresh(reset = false) {
    if (!active) return;
    loading = true;
    snapErr = "";
    try {
      const m = reset && !router.menuPath.startsWith("/v0/resource/") ? "POST" : "GET";
      const r = await pluginRoute(`${router.menuPath}${reset ? "?action=reset" : ""}`, m);
      snap = parseOmniRouteHTML(r.body);
      if (reset) store.notify("Cooldowns and failures reset.");
    } catch (e) {
      snapErr = text(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (active) refresh();
  });
  $effect(() => every(15_000, () => (active && !editing ? refresh() : Promise.resolve())));

  function startEdit() {
    store.act(async () => {
      const val = (await configValue(cfgPath, {})) as Data;
      draftCfg = parseOmniRouteSettings(val);
      draftCombos = parseCombos(val.combos);
      editing = true;
    });
  }

  function saveCombos(e: SubmitEvent) {
    e.preventDefault();
    const names = draftCombos.map((c) => c.name.trim()).filter(Boolean);
    if (new Set(names).size !== names.length) return store.notify("Combo names must be unique.", true);
    store.act(async () => {
      const val = (await configValue(cfgPath, {})) as Data;
      const next = serializeOmniRouteSettings(val, draftCfg);
      next.combos = serializeCombos(draftCombos);
      await api(cfgPath, "PUT", next);
      editing = false;
      await store.config.load(true);
      store.notify("Routing & combos saved.");
      refresh();
    });
  }

  async function runProbe(e: SubmitEvent) {
    e.preventDefault();
    const k = probe.key || clientKeys[0] || "";
    const m = probe.model || savedCombos[0]?.name || "";
    if (!k || !m) return (probe.err = "Select a model/combo and provide a client key.");
    probe.running = true;
    probe.res = "";
    probe.err = "";
    try {
      const r = await testChat(k, m, probe.prompt || "Reply with OK.");
      probe.res = `${r.ms}ms · ${r.model}: ${r.reply || "(empty)"}`;
      refresh();
    } catch (err) {
      probe.err = text(err);
    } finally {
      probe.running = false;
    }
  }

  function copy(v: string) {
    navigator.clipboard?.writeText(v).then(() => store.notify(`Copied ${v}`));
  }

  // Combo lifecycle: duplicate, export and import, all against the saved combos.
  function saveCombosList(next: ComboEntry[], done: string) {
    if (next.map((c) => c.name).filter(Boolean).length !== next.filter((c) => c.name.trim()).length) return;
    store.act(async () => {
      const val = (await configValue(cfgPath, {})) as Data;
      await api(cfgPath, "PUT", { ...serializeOmniRouteSettings(val, parseOmniRouteSettings(val)), combos: serializeCombos(next) });
      await store.config.load(true);
      refresh();
    }, done);
  }
  function duplicate(c: ComboEntry) {
    const names = new Set(savedCombos.map((x) => x.name));
    let name = `${c.name}-copy`;
    for (let n = 2; names.has(name); n++) name = `${c.name}-copy-${n}`;
    saveCombosList([...savedCombos, { ...c, name }], "Combo duplicated.");
  }
  function exportCombos() {
    download(new Blob([JSON.stringify(serializeCombos(savedCombos), null, 2)], { type: "application/json" }), "combos.json");
  }
  let importText = $state("");
  function importCombos() {
    let parsed: unknown;
    try {
      parsed = JSON.parse(importText);
    } catch {
      return store.notify("Import needs valid JSON.", true);
    }
    const next = parseCombos(parsed);
    if (!next.length) return store.notify("No combos found in that JSON.", true);
    const names = new Set(savedCombos.map((c) => c.name));
    const dup = next.filter((c) => names.has(c.name));
    if (dup.length) return store.notify(`Names already used: ${dup.map((c) => c.name).join(", ")}`, true);
    saveCombosList([...savedCombos, ...next], `${next.length} combos imported.`);
    importText = "";
  }

  // Dry-run route simulator: which targets exist, their state, and the first the strategy would try.
  let simName = $state("");
  const sim = $derived(simName.trim() ? simulateRoute(simName, savedCombos, store.creds.data || []) : null);
  const simChoices = $derived([...new Set([...savedCombos.map((c) => c.name), ...sug.models])]);
  // Global routing & resilience settings, read from and written to the live config.
  const routingCfg2 = $derived(readPath(store.config.data || {}, "routing", {}) as Data);
  const quotaCfg = $derived(readPath(store.config.data || {}, "quota-exceeded", {}) as Data);
  function setRouting(path: string, value: unknown) {
    const current = readPath(store.config.data || {}, `routing/${path}`);
    store.act(() => store.replace(`routing/${path}`, current, value), "Routing setting saved.");
  }
  function setQuota(path: string, value: boolean) {
    store.act(() => store.replace(`quota-exceeded/${path}`, readPath(quotaCfg, path, false), value, false), "Saved.");
  }
</script>

<div class="head">
  <h1>Routing & combos<span>{savedCombos.length}</span></h1>
  {#if active}
    <button class="key" disabled={loading} onclick={() => refresh()}>Refresh</button>
    <button class="key" disabled={loading || store.busy} onclick={() => refresh(true)}>Reset cooldowns</button>
    {#if !editing}
      <button class="key" onclick={() => (probe.open = !probe.open)}>{probe.open ? "Hide test" : "Test combo"}</button>
      <button class="key primary" disabled={store.busy} onclick={startEdit}>Edit combos & settings</button>
    {/if}
  {:else}
    <a class="key" href="#plugins">Manage plugins</a>
  {/if}
</div>

{#if editing}
  <section class="stack">
    <datalist id="omni-providers">{#each sug.providers as p}<option value={p}></option>{/each}</datalist>
    <datalist id="omni-models">{#each sug.models as m}<option value={m}></option>{/each}</datalist>
    <form class="stack" onsubmit={saveCombos}>
      <h2>OmniRoute settings</h2>
      <div class="form">
        <label class="field">Scheduler strategy
          <select bind:value={draftCfg.strategy}>
            {#each OMNIROUTE_STRATEGIES as s}<option value={s}>{s}</option>{/each}
          </select>
        </label>
        <label class="field">Cooldown (s)<input type="number" min="1" bind:value={draftCfg.cooldown_seconds} /></label>
        <label class="field">Max failures<input type="number" min="1" bind:value={draftCfg.max_failures} /></label>
        <label class="field">Stats path<input placeholder="optional" bind:value={draftCfg.stats_path} /></label>
        <label class="field">Laya URL<input placeholder="http://127.0.0.1:8787/ask" bind:value={draftCfg.laya_url} /></label>
        <label class="field">Laya timeout (ms)<input type="number" min="50" bind:value={draftCfg.laya_timeout_ms} /></label>
      </div>
      <div class="row">
        <label class="check"><input type="checkbox" bind:checked={draftCfg.anti_model_fallback} />Anti-model fallback</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.opencode_cloak} />OpenCode cloak</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.rephrase_coding_keywords} />Rephrase coding keywords</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.prompt_injection_guard} />Injection guard</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.block_prompt_injection} />Block injections</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.strict_antigravity_project} />Strict Antigravity project</label>
        <label class="check"><input type="checkbox" bind:checked={draftCfg.strip_antigravity_headers} />Strip Antigravity headers</label>
      </div>
      <div class="section-head">
        <h2>Combos</h2>
        <button type="button" class="key" onclick={() => (draftCombos = [...draftCombos, { name: "", aliases: "", strategy: draftCfg.strategy, targets: [{ provider: "", model: "" }] }])}>Add combo</button>
      </div>
      {#each draftCombos as c, ci (ci)}
        <div class="item stack">
          <div class="form">
            <label class="field">Combo name<input required placeholder="coding" bind:value={c.name} /></label>
            <label class="field">Aliases (comma-separated)<input placeholder="code-fast, default" bind:value={c.aliases} /></label>
            <label class="field">Strategy
              <select bind:value={c.strategy}>
                {#each OMNIROUTE_STRATEGIES as s}<option value={s}>{s}</option>{/each}
              </select>
            </label>
            <button type="button" class="key small quiet danger" onclick={() => (draftCombos = draftCombos.filter((_, n) => n !== ci))}>Delete combo</button>
          </div>
          {#each c.targets as t, ti (ti)}
            <div class="form">
              <label class="field">Provider<input list="omni-providers" required placeholder="anymodel" bind:value={t.provider} /></label>
              <label class="field">Model<input list="omni-models" required placeholder="anymodel/cx/gpt-6.1-sol" bind:value={t.model} /></label>
              <label class="field">Weight<input type="number" min="0" placeholder="1" bind:value={t.weight} /></label>
              <button type="button" class="key small" disabled={ti === 0} onclick={() => (c.targets = moveItem(c.targets, ti, -1))}>Up</button>
              <button type="button" class="key small" disabled={ti === c.targets.length - 1} onclick={() => (c.targets = moveItem(c.targets, ti, 1))}>Down</button>
              <button type="button" class="key small quiet danger" onclick={() => (c.targets = c.targets.filter((_, n) => n !== ti))}>Remove</button>
            </div>
          {/each}
          <button type="button" class="key small" onclick={() => (c.targets = [...c.targets, { provider: "", model: "" }])}>Add target</button>
        </div>
      {:else}<p class="legend">No combos configured.</p>{/each}
      <div class="row">
        <button class="key primary" disabled={store.busy}>Save combos & settings</button>
        <button type="button" class="key quiet" onclick={() => (editing = false)}>Cancel</button>
      </div>
    </form>
  </section>
{:else}
  <section class="section">
    <div class="section-head">
      <h2>Overview</h2>
      <span class="legend">Global scheduler: <strong>{strat.name}</strong></span>
    </div>
    {#if snap?.cards.length}
      <div class="chips">
        {#each snap.cards as card}<span class="chip">{card.label}: <strong>{card.value}</strong></span>{/each}
      </div>
    {:else if !active}
      <div class="state">
        <div class="row"><span class="lamp off"></span>Smart router plugin not active</div>
        <p>Enable <code>cpa-smart-router</code> or <code>omniroute-router</code> on <a href="#plugins">Plugins</a> for multi-provider combos, fallback chains, and live router metrics.</p>
      </div>
    {:else if snapErr}
      <p class="note error"><span class="lamp bad"></span>{snapErr}</p>
    {/if}
  </section>

  <section class="section">
    <div class="section-head">
      <h2>Route simulator</h2>
      <span class="legend">Dry run: which targets exist and which one is picked. No request is sent.</span>
    </div>
    <div class="row">
      <input class="grow" list="sim-models" placeholder="Combo or model name, e.g. coding" bind:value={simName} />
      <datalist id="sim-models">{#each simChoices as c}<option value={c}></option>{/each}</datalist>
    </div>
    {#if sim}
      {#if sim.targets.length}
        <p class="legend">{sim.via} · strategy {sim.strategy || "—"} · {sim.targets.length} target{sim.targets.length > 1 ? "s" : ""}</p>
        <ul class="list">
          {#each sim.targets as t, i (i)}
            <li class="item usage-row">
              <span class="row grow"><span class="lamp {t.status === 'selected' ? 'ok' : t.status === 'ready' ? 'off' : t.status === 'cooling' ? 'warn' : 'bad'}"></span><strong>{i + 1}. {t.provider || "model"}{t.provider ? ":" : ""}{t.model}</strong>{#if t.weight}<span class="legend">w {t.weight}</span>{/if}</span>
              <span class="legend grow">{t.status === "selected" ? "selected next" : t.detail}</span>
              <span class="num count">{t.status}</span>
            </li>
          {/each}
        </ul>
      {:else}<p class="muted">No targets resolved. Check the combo’s targets on the router plugin.</p>{/if}
    {/if}
  </section>

  <section class="section">
    <div class="section-head"><h2>Resilience</h2><span class="legend">Saved under <code>routing</code> and <code>quota-exceeded</code>.</span></div>
    <div class="form">
      <label class="field">Session affinity
        <select value={routingCfg2["session-affinity"] ? "on" : "off"} onchange={(e) => setRouting("session-affinity", e.currentTarget.value === "on")}>
          <option value="off">off</option><option value="on">on</option>
        </select>
      </label>
      <label class="field">Retry attempts<input type="number" min="0" value={readPath(routingCfg2, "retry/request-retry", "")} placeholder="default" onchange={(e) => setRouting("retry/request-retry", Number(e.currentTarget.value) || 0)} /></label>
      <label class="field">Max retry credentials<input type="number" min="0" value={readPath(routingCfg2, "retry/max-retry-credentials", "")} placeholder="default" onchange={(e) => setRouting("retry/max-retry-credentials", Number(e.currentTarget.value) || 0)} /></label>
      <label class="field">Transient cooldown (s)<input type="number" min="0" value={readPath(routingCfg2, "cooldown/transient-error-cooldown-seconds", "")} placeholder="default" onchange={(e) => setRouting("cooldown/transient-error-cooldown-seconds", Number(e.currentTarget.value) || 0)} /></label>
      <label class="field">Force model prefix<input value={routingCfg2["force-model-prefix"] ?? ""} placeholder="none" onchange={(e) => setRouting("force-model-prefix", e.currentTarget.value.trim())} /></label>
    </div>
    <div class="row">
      <label class="check"><input type="checkbox" checked={readPath(routingCfg2, "cooldown/disable-cooling", false) === true} onchange={(e) => setRouting("cooldown/disable-cooling", e.currentTarget.checked)} />Disable cooling</label>
      <label class="check"><input type="checkbox" checked={readPath(quotaCfg, "switch-project", false) === true} onchange={(e) => setQuota("switch-project", e.currentTarget.checked)} />Switch project on quota</label>
      <label class="check"><input type="checkbox" checked={readPath(quotaCfg, "switch-preview-model", false) === true} onchange={(e) => setQuota("switch-preview-model", e.currentTarget.checked)} />Switch preview model on quota</label>
    </div>
  </section>

  {#if probe.open}
    <section class="section">
      <h2>Test combo</h2>
      <form class="form" onsubmit={runProbe}>
        <label class="field">Combo / model
          <input list="probe-models" placeholder={savedCombos[0]?.name || "coding"} bind:value={probe.model} />
          <datalist id="probe-models">{#each probeChoices as c}<option value={c}></option>{/each}</datalist>
        </label>
        <label class="field">Client key<input type="password" autocomplete="off" placeholder={clientKeys[0] ? "Using first client key" : "sk-..."} bind:value={probe.key} /></label>
        <label class="field">Prompt<input bind:value={probe.prompt} /></label>
        <button class="key primary" disabled={probe.running}>{probe.running ? "Testing…" : "Run test"}</button>
      </form>
      {#if probe.res}<p class="note"><span class="lamp ok"></span>{probe.res}</p>{/if}
      {#if probe.err}<p class="note error"><span class="lamp bad"></span>{probe.err}</p>{/if}
    </section>
  {/if}

  <Load res={store.config} what="Combos">
    {#snippet children()}
      <section class="section">
        <div class="section-head">
          <h2>Combos</h2>
          <span class="legend">Virtual models routed across fallback targets</span>
          <button type="button" class="key small quiet" onclick={exportCombos}>Export</button>
          <button type="button" class="key small quiet" onclick={() => (importText = importText ? "" : "[\n  { \"name\": \"coding\", \"strategy\": \"priority\", \"targets\": [] }\n]")}>Import</button>
        </div>
        {#if importText}
          <div class="stack">
            <label class="field">Combos as JSON<textarea class="code" rows="6" bind:value={importText}></textarea></label>
            <div class="row"><button class="key small" disabled={store.busy} onclick={importCombos}>Import combos</button><button class="key small quiet" onclick={() => (importText = "")}>Cancel</button></div>
          </div>
        {/if}
        {#if savedCombos.length}
          <ul class="list">
            {#each savedCombos as c}
              <li class="item stack">
                <div class="row">
                  <strong>{c.name}</strong>
                  {#if c.aliases}<span class="legend">({c.aliases})</span>{/if}
                  <span class="chip">{c.strategy}</span>
                  <button type="button" class="key small quiet" onclick={() => copy(c.name)}>Copy</button>
                  <button type="button" class="key small quiet" onclick={() => duplicate(c)}>Duplicate</button>
                </div>
                <div class="chips">
                  {#each c.targets as t, ti}
                    <span class="chip">{ti > 0 ? "→ " : ""}{t.provider}:{t.model}{t.weight ? ` (w:${t.weight})` : ""}</span>
                  {/each}
                </div>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="legend">No combos configured yet.</p>
        {/if}
      </section>
    {/snippet}
  </Load>

  {#if modelsSorted.length || snap?.credentials.length}
    <div class="row">
      <input class="grow" placeholder="Filter models or auth IDs…" bind:value={healthQ} />
      {#each ["all", "ready", "cooling"] as st}
        <button type="button" class="key small {healthStatus === st ? 'primary' : ''}" onclick={() => (healthStatus = st)}>{st}</button>
      {/each}
    </div>
  {/if}

  {#if modelsSorted.length}
    <section class="section">
      <h2>Model health <span>{modelsFiltered.length}</span></h2>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Model</th><th class="count">Req</th><th class="count">Fail</th><th class="count">Mismatch</th><th class="count">Tokens</th><th>Status</th></tr></thead>
          <tbody>
            {#each modelsFiltered as m (m.model)}
              <tr>
                <td><code>{m.model}</code></td>
                <td class="num count">{m.requests.toLocaleString()}</td>
                <td class="num count">{m.failures.toLocaleString()}</td>
                <td class="num count">{m.mismatches.toLocaleString()}</td>
                <td class="num count">{m.tokens.toLocaleString()}</td>
                <td><span class="lamp {m.status.toLowerCase() === 'ready' ? 'ok' : 'warn'}"></span> {m.status}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  {/if}

  <section class="section">
    <h2>Credential health{#if snap?.credentials.length} <span>{credsFiltered.length}</span>{/if}</h2>
    {#if snap?.credentials.length}
      <div class="table-wrap">
        <table>
          <thead><tr><th>Auth ID</th><th class="count">Req</th><th class="count">Fail</th><th class="count">Tokens</th><th>Status</th></tr></thead>
          <tbody>
            {#each credsFiltered as c (c.authId)}
              <tr>
                <td><code>{c.authId}</code></td>
                <td class="num count">{c.requests}</td>
                <td class="num count">{c.failures}</td>
                <td class="num count">{c.tokens}</td>
                <td><span class="lamp {c.status.toLowerCase() === 'ready' ? 'ok' : 'warn'}"></span> {c.status}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else if creds.length}
      <ul class="list">
        {#each creds as r}
          <li class="item">
            <span class="lamp {r.s.lamp}"></span>
            <span class="grow"><strong>{credName(r.a)}</strong> <small class="legend">{label(provider(r.a))}</small></span>
            <span class="legend">{r.s.label}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="legend">No credentials connected.</p>
    {/if}
  </section>
{/if}
