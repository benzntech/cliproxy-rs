<script lang="ts">
  import { store } from "../store.svelte";
  import { readPath, readConditions, writeConditions, blankConditions, type Data, type PayloadConditions } from "../core";
  import Load from "../Load.svelte";

  const kinds: [string, string][] = [
    ["default", "Set a value the request lacks."],
    ["default-raw", "Default, with raw JSON values."],
    ["override", "Always set the value."],
    ["override-raw", "Override, with raw JSON values."],
    ["filter", "Remove paths from the request."],
  ];
  let kind = $state("default");
  let form = $state({ model: "*", protocol: "", params: '{\n  "temperature": 0.7\n}' });
  let cond = $state<PayloadConditions>(blankConditions());
  let showCond = $state(false);
  // Index of the rule being edited, or -1 when adding a new one.
  let editAt = $state(-1);
  let edit = $state({ model: "*", protocol: "", params: "" });
  const payload = $derived(readPath(store.config.data || {}, "requests/payload", {}) as Data);
  const rules = $derived((payload[kind] || []) as Data[]);
  const write = (next: Data[], done: string) => store.act(() => store.replace(`requests/payload/${kind}`, rules, next), done);
  function add(e: SubmitEvent) {
    e.preventDefault();
    let params: unknown;
    try {
      params = JSON.parse(form.params);
    } catch {
      return store.notify("Parameters must be valid JSON.", true);
    }
    const list = Array.isArray(params);
    if (kind === "filter" ? !list : list || !params || typeof params !== "object")
      return store.notify(kind === "filter" ? "Filter parameters are a JSON list of paths." : "Parameters are a JSON object of path → value.", true);
    const model = writeConditions({ name: form.model.trim(), ...(form.protocol ? { protocol: form.protocol } : {}) }, cond);
    write([...rules, { models: [model], params }], "Rule added.").then((ok) => ok && ((form.params = '{\n  "temperature": 0.7\n}'), (cond = blankConditions())));
  }
  function startEdit(i: number) {
    const rule = rules[i];
    editAt = i;
    const m = (rule.models || [])[0] || {};
    edit = { model: String(m.name || "*"), protocol: String(m.protocol || ""), params: JSON.stringify(rule.params, null, 2) };
    cond = readConditions(rule) || blankConditions();
  }
  function saveEdit(e: SubmitEvent) {
    e.preventDefault();
    let params: unknown;
    try {
      params = JSON.parse(edit.params);
    } catch {
      return store.notify("Parameters must be valid JSON.", true);
    }
    const base = (rules[editAt]?.models || [])[0] || {};
    const model = writeConditions({ ...base, name: edit.model.trim(), ...(edit.protocol ? { protocol: edit.protocol } : {}) }, cond);
    if (!edit.protocol) delete model.protocol;
    write(
      rules.map((r, n) => (n === editAt ? { ...r, models: [model], params } : r)),
      "Rule saved.",
    ).then((ok) => ok && (editAt = -1));
  }
</script>

{#snippet conditions(c: PayloadConditions)}
  <details class="fallback" open>
    <summary>Conditions</summary>
    <div class="form">
      <label class="field">From protocol<select bind:value={c.fromProtocol}><option value="">Any</option>{#each ["openai", "claude", "gemini", "codex", "antigravity"] as p}<option>{p}</option>{/each}</select></label>
      <label class="field">Header matches (one per line, name: value)<textarea class="code" rows="2" bind:value={c.headers} placeholder="x-client: cursor"></textarea></label>
    </div>
    <div class="form">
      <label class="field">Match (JSON path → value)<textarea class="code" rows="2" bind:value={c.match}></textarea></label>
      <label class="field">Not match<textarea class="code" rows="2" bind:value={c.notMatch}></textarea></label>
    </div>
    <div class="form">
      <label class="field">Paths that must exist<input bind:value={c.exist} placeholder="messages, tools" /></label>
      <label class="field">Paths that must not exist<input bind:value={c.notExist} placeholder="system" /></label>
    </div>
  </details>
{/snippet}

<div class="head">
  <h1>Payload rules</h1>
  <a class="key" href="#config"><svg class="i" aria-hidden="true"><use href="#i-edit" /></svg>Edit in Configuration</a>
</div>

<div class="seg" role="group" aria-label="Rule type">
  {#each kinds as [k]}<button aria-pressed={kind === k} onclick={() => (kind = k)}>{k}<b>{(payload[k] || []).length || ""}</b></button>{/each}
</div>
<Load res={store.config} what="Payload rules">
  {#snippet children()}
    <section class="section">
      <p class="muted">{kinds.find((k) => k[0] === kind)?.[1]} Rules match on model name, protocol, headers and request shape.</p>
      {#if rules.length}
        <ul class="list">
          {#each rules as rule, i}
            {@const c = readConditions(rule)}
            <li class="item rule">
              {#if editAt === i}
                <form class="stack grow" onsubmit={saveEdit}>
                  <div class="form">
                    <label class="field">Model pattern<input required bind:value={edit.model} /></label>
                    <label class="field">Protocol<select bind:value={edit.protocol}><option value="">Any</option>{#each ["openai", "claude", "gemini", "codex", "antigravity"] as p}<option>{p}</option>{/each}</select></label>
                  </div>
                  {@render conditions(cond)}
                  <label class="field">{kind === "filter" ? "Paths, as a JSON list" : "Values, as a JSON object of path → value"}<textarea class="code" rows="5" spellcheck="false" bind:value={edit.params}></textarea></label>
                  <div class="row"><button class="key primary" disabled={store.busy}>Save rule</button><button type="button" class="key quiet" onclick={() => (editAt = -1)}>Cancel</button></div>
                </form>
              {:else}
                <div class="stack grow">
                  <div class="chips">
                    {#each rule.models || [] as m}
                      <span class="chip">{m.name}{m.protocol ? ` · ${m.protocol}` : ""}{m["from-protocol"] ? ` from ${m["from-protocol"]}` : ""}</span>
                    {/each}
                  </div>
                  {#if c && (c.exist || c.notExist || c.match !== "{}" || c.notMatch !== "{}" || c.headers)}<span class="legend">conditions on headers, match and paths</span>{/if}
                  <pre class="legend">{JSON.stringify(rule.params, null, 2)}</pre>
                </div>
                <div class="row">
                  <button class="key small" disabled={store.busy} onclick={() => startEdit(i)}>Edit</button>
                  <button class="key small quiet danger" disabled={store.busy} onclick={() => write(rules.filter((_, n) => n !== i), "Rule removed.")}>Remove</button>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}<p class="note"><span class="lamp off"></span>No {kind} rules.</p>{/if}
      <form class="stack" onsubmit={add}>
        <div class="form">
          <label class="field">Model pattern<input required bind:value={form.model} /></label>
          <label class="field">Protocol<select bind:value={form.protocol}><option value="">Any</option>{#each ["openai", "claude", "gemini", "codex", "antigravity"] as p}<option>{p}</option>{/each}</select></label>
          <label class="check"><input type="checkbox" bind:checked={showCond} />Add conditions</label>
        </div>
        {#if showCond}{@render conditions(cond)}{/if}
        <label class="field">{kind === "filter" ? "Paths, as a JSON list" : "Values, as a JSON object of path → value"}<textarea class="code" rows="5" spellcheck="false" bind:value={form.params}></textarea></label>
        <div class="row"><button class="key primary" disabled={store.busy}><svg class="i" aria-hidden="true"><use href="#i-plus" /></svg>Add rule</button></div>
      </form>
    </section>
  {/snippet}
</Load>
