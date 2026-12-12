<script lang="ts">
  import { store } from "../store.svelte";
  import { readPath, SETTINGS_TABS, SETTINGS_FIELDS, type Data, type Field } from "../core";
  import Config from "./Config.svelte";

  const ALL_TABS = [...SETTINGS_TABS, "Raw YAML / JSON"] as const;
  let tab = $state<string>(ALL_TABS[0]);
  const fields = $derived(SETTINGS_FIELDS.filter((f) => f[0] === tab));
  const value = (path: string) => readPath(store.config.data || {}, path, undefined);
  /** Writes one field, checking the server copy first so a concurrent edit is not lost. */
  function save(f: Field, raw: string | boolean) {
    const [, path, , kind] = f;
    const before = value(path);
    let next: unknown;
    if (kind === "bool") next = raw as boolean;
    else if (kind === "int") next = raw === "" ? 0 : Number(raw);
    else if (kind === "list") next = String(raw).split(",").map((s) => s.trim()).filter(Boolean);
    else next = String(raw).trim();
    store.act(() => store.replace(path, before, next), "Saved.");
  }
  const text = (v: Data | unknown) => {
    if (Array.isArray(v)) return v.join(", ");
    if (v === undefined || v === null) return "";
    return String(v);
  };
</script>

<div class="head">
  <h1>Settings</h1>
</div>
<p class="muted">Configure routing, cooldowns, streaming, logging, server, and raw YAML/JSON in one place.</p>

<div class="seg" role="group" aria-label="Section">
  {#each ALL_TABS as t}<button aria-pressed={tab === t} onclick={() => (tab = t)}>{t}</button>{/each}
</div>

{#if tab === "Raw YAML / JSON"}
  <Config embedded={true} />
{:else}
  <section class="section">
    {#if !store.config.data}
      <p class="muted">Loading configuration…</p>
    {:else}
      <div class="form">
        {#each fields as f (f[1])}
          {@const [, path, label, kind, hint] = f}
          {@const v = value(path)}
          {#if kind === "bool"}
            <label class="check"><input type="checkbox" checked={v === true} onchange={(e) => save(f, e.currentTarget.checked)} />{label}</label>
          {:else}
            <label class="field">{label}
              <input
                value={text(v)}
                placeholder={hint || (v === undefined ? "default" : "")}
                inputmode={kind === "int" ? "numeric" : undefined}
                onchange={(e) => save(f, e.currentTarget.value)}
              />
            </label>
          {/if}
        {/each}
      </div>
      <p class="legend">An unchanged field keeps the server default. Each save checks the server copy first.</p>
    {/if}
  </section>
{/if}
