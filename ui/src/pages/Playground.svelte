<script lang="ts">
  import { store } from "../store.svelte";
  import { clientModels, sseChat, rawClientCall, protocolBody, protocolPath, PROTOCOLS, type ChatMessage, type ChatMetrics } from "../api";
  import { readPath, parseCombos, mask, newKey, type ComboEntry } from "../core";
  import Load from "../Load.svelte";

  const keys = $derived(readPath(store.config.data || {}, "access/api-keys", []) as string[]);
  const combos = $derived(parseCombos(readPath(store.config.data || {}, "plugins/configs/cpa-smart-router/combos", [])) as ComboEntry[]);
  const legacyCombos = $derived(parseCombos(readPath(store.config.data || {}, "plugins/configs/omniroute-router/combos", [])) as ComboEntry[]);
  const allCombos = $derived([...combos, ...legacyCombos]);
  let models = $state<string[]>([]);
  let keyIdx = $state(0);
  let ephemeral = $state("");
  const key = $derived(ephemeral.trim() || keys[Math.min(keyIdx, Math.max(0, keys.length - 1))] || "");
  const modelChoices = $derived([...new Set([...allCombos.map((c) => c.name), ...models])]);

  let tab = $state<"chat" | "compare" | "api">("chat");
  const tabs = [
    ["chat", "Chat"],
    ["compare", "Compare"],
    ["api", "API / protocol"],
  ] as const;

  // Chat state
  let model = $state("");
  let prompt = $state("Reply with one sentence: what is this proxy?");
  let temperature = $state(0.7);
  let maxTokens = $state(512);
  let streaming = $state(true);
  let busy = $state(false);
  let error = $state("");
  let reply = $state("");
  let metrics = $state<ChatMetrics | null>(null);
  let controller: AbortController | null = null;
  let history = $state<ChatMessage[]>([]);

  async function loadModels() {
    if (!key) return;
    try {
      models = await clientModels(key);
      if (!model || !models.includes(model)) model = modelChoices[0] || models[0] || "";
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    if (key) loadModels();
  });

  async function send() {
    const p = prompt.trim();
    if (!p || busy || !key || !model) return;
    busy = true;
    error = "";
    reply = "";
    metrics = null;
    const messages: ChatMessage[] = [...history, { role: "user", content: p }];
    controller = new AbortController();
    try {
      metrics = await sseChat(key, model, messages, (t) => (reply = t), controller.signal, { temperature, max_tokens: maxTokens });
      history = [...messages, { role: "assistant", content: reply }];
    } catch (e) {
      if ((e as Error).name !== "AbortError") error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
      controller = null;
    }
  }
  function stop() {
    controller?.abort();
    busy = false;
  }

  // Compare state
  let leftModel = $state("");
  let rightModel = $state("");
  let leftOut = $state("");
  let rightOut = $state("");
  let leftM = $state<ChatMetrics | null>(null);
  let rightM = $state<ChatMetrics | null>(null);
  let comparing = $state(false);
  async function compare() {
    const p = prompt.trim();
    if (!p || !key || comparing) return;
    comparing = true;
    error = "";
    leftOut = rightOut = "";
    leftM = rightM = null;
    const lm = leftModel || modelChoices[0] || "";
    const rm = rightModel || modelChoices[1] || modelChoices[0] || "";
    try {
      await Promise.all([
        sseChat(key, lm, [{ role: "user", content: p }], (t) => (leftOut = t), undefined, { temperature, max_tokens: maxTokens }).then((m) => (leftM = m)),
        sseChat(key, rm, [{ role: "user", content: p }], (t) => (rightOut = t), undefined, { temperature, max_tokens: maxTokens }).then((m) => (rightM = m)),
      ]);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      comparing = false;
    }
  }

  // API / protocol tester
  let protocol = $state<(typeof PROTOCOLS)[number]["id"]>("chat");
  let payload = $state(protocolBody("chat", "", "Hello"));
  let result = $state<{ status: number; ms: number; headers: [string, string][]; body: string } | null>(null);
  let calling = $state(false);
  function pickProtocol(p: (typeof PROTOCOLS)[number]["id"]) {
    protocol = p;
    payload = protocolBody(p, model, prompt);
    result = null;
  }
  async function callApi() {
    if (!key || calling) return;
    calling = true;
    error = "";
    result = null;
    try {
      result = await rawClientCall(key, protocolPath(protocol, model), "POST", payload);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      calling = false;
    }
  }
  const curl = $derived(
    `curl ${protocolPath(protocol, model)} -H 'Authorization: Bearer ${key || "sk-..."}' -H 'Content-Type: application/json' -d '${payload.replaceAll("'", "'\\''")}'`,
  );

  const clone = (t: string) => navigator.clipboard?.writeText(t).then(() => store.notify("Copied."));
  function copy(v: string) {
    void clone(v);
  }
</script>

<div class="head">
  <h1>Playground</h1>
  <div class="seg" role="group" aria-label="Mode">
    {#each tabs as [id, name]}<button aria-pressed={tab === id} onclick={() => (tab = id)}>{name}</button>{/each}
  </div>
</div>

<Load res={store.config} what="Client keys">
  {#snippet children()}
    {#if !keys.length}
      <div class="state">
        <div class="row"><span class="lamp warn"></span>No client key yet</div>
        <p>The playground speaks to the proxy as a tool does, with a client key. Create one under Client keys, or paste a key just below.</p>
        <button class="key primary" disabled={store.busy} onclick={() => store.act(() => store.replace("access/api-keys", keys, [...keys, newKey()]), "Client key created.")}>
          <svg class="i" aria-hidden="true"><use href="#i-plus" /></svg>Create a client key
        </button>
      </div>
    {/if}
    <section class="section">
      <div class="form">
        {#if keys.length}
          <label class="field">Client key<select bind:value={keyIdx}>{#each keys as k, i}<option value={i}>{mask(k)}</option>{/each}</select></label>
        {/if}
        <label class="field">Or paste a key<input type="password" autocomplete="new-password" data-bwignore="true" data-1p-ignore="true" placeholder="sk-…" bind:value={ephemeral} /></label>
        <label class="field">Model or combo
          <input list="pg-models" placeholder={modelChoices[0] || "model"} bind:value={model} />
          <datalist id="pg-models">{#each modelChoices as m}<option value={m}></option>{/each}</datalist>
        </label>
        <button class="key" disabled={!key} onclick={loadModels}>Refresh models</button>
      </div>
      {#if error}<p class="note error" role="alert"><span class="lamp bad"></span>{error}</p>{/if}
    </section>

    {#if tab === "chat"}
      <section class="section">
        <div class="form">
          <label class="field grow">Prompt<textarea class="code" rows="3" bind:value={prompt}></textarea></label>
        </div>
        <div class="form">
          <label class="field">Temperature<input type="number" min="0" max="2" step="0.1" bind:value={temperature} /></label>
          <label class="field">Max tokens<input type="number" min="1" bind:value={maxTokens} /></label>
          <label class="check"><input type="checkbox" bind:checked={streaming} />Stream tokens</label>
          {#if busy}<button class="key" onclick={stop}>Stop</button>{:else}<button class="key primary" disabled={!key || !model} onclick={send}>Send</button>{/if}
          {#if history.length}<button class="key quiet" onclick={() => (history = [], reply = "", metrics = null)}>Clear</button>{/if}
        </div>
        {#if metrics}
          <div class="window display live-readings">
            <div class="reading"><span class="legend">First token</span><strong>{metrics.ttft ?? "—"}<small>&nbsp;ms</small></strong></div>
            <div class="reading"><span class="legend">Total</span><strong>{metrics.ms}<small>&nbsp;ms</small></strong><span class="legend">{metrics.output ? (metrics.output / (metrics.ms / 1000)).toFixed(1) : "—"} tok/s</span></div>
            <div class="reading"><span class="legend">Tokens</span><strong>{metrics.input + metrics.output}</strong><span class="legend">{metrics.input} in · {metrics.output} out</span></div>
          </div>
        {/if}
        {#if reply || busy}
          <div class="code-window" aria-live="polite"><div>{reply || "Waiting for the first token…"}</div></div>
        {/if}
        {#if history.length > 1}
          <details class="fallback"><summary>Conversation, {history.length} turns</summary>
            <ul class="plain">
              {#each history as m}<li class="legend"><strong>{m.role}</strong> {m.content}</li>{/each}
            </ul>
          </details>
        {/if}
      </section>
    {:else if tab === "compare"}
      <section class="section">
        <div class="form">
          <label class="field">Left<input list="pg-models" bind:value={leftModel} placeholder={modelChoices[0] || "model"} /></label>
          <label class="field">Right<input list="pg-models" bind:value={rightModel} placeholder={modelChoices[1] || "model"} /></label>
          <label class="field grow">Prompt<textarea class="code" rows="2" bind:value={prompt}></textarea></label>
          <button class="key primary" disabled={!key || comparing} onclick={compare}>{comparing ? "Running…" : "Compare"}</button>
        </div>
        <div class="compare">
          {#each [{ name: leftModel || modelChoices[0], out: leftOut, m: leftM }, { name: rightModel || modelChoices[1] || modelChoices[0], out: rightOut, m: rightM }] as side, i}
            <div class="stack">
              <div class="row"><strong class="ellipsis">{side.name || (i ? "right" : "left")}</strong>
                {#if side.m}<span class="legend">{side.m.ttft ?? "—"} ms first · {side.m.ms} ms · {side.m.input + side.m.output} tok</span>{/if}
              </div>
              <div class="code-window"><div>{side.out || (comparing ? "Running…" : "No output yet.")}</div></div>
            </div>
          {/each}
        </div>
      </section>
    {:else}
      <section class="section">
        <div class="seg" role="group" aria-label="Protocol">
          {#each PROTOCOLS as p}<button aria-pressed={protocol === p.id} onclick={() => pickProtocol(p.id)}>{p.name}</button>{/each}
        </div>
        <p class="legend">{protocolPath(protocol, model)} · sent with the client key, exactly as a tool would.</p>
        <label class="field">Request body<textarea class="code" rows="8" bind:value={payload}></textarea></label>
        <div class="row">
          <button class="key primary" disabled={!key || calling} onclick={callApi}>{calling ? "Sending…" : "Send"}</button>
          <button class="key quiet" onclick={() => copy(curl)}><svg class="i" aria-hidden="true"><use href="#i-copy" /></svg>Copy as cURL</button>
        </div>
        {#if result}
          <div class="row"><span class="lamp {result.status < 400 ? 'ok' : 'bad'}"></span><strong>{result.status}</strong><span class="legend">{result.ms} ms · {result.headers.length} headers</span></div>
          <pre class="code-window request">{result.body}</pre>
        {/if}
      </section>
    {/if}
  {/snippet}
</Load>
