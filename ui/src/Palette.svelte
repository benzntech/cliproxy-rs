<script lang="ts">
  import { tick, untrack } from "svelte";
  import { store, pages } from "./store.svelte";
  import { readPath, parseCombos, credName, type Data } from "./core";

  let { open = $bindable(false) }: { open?: boolean } = $props();
  let query = $state("");
  let active = $state(0);
  let input = $state<HTMLInputElement>();

  type Item = { id: string; label: string; hint: string; go: string; run?: () => void };
  const combos = $derived(parseCombos(readPath(store.config.data || {}, "plugins/configs/cpa-smart-router/combos", [])) as Data[]);
  const accounts = $derived((store.creds.data || []) as Data[]);
  const items = $derived<Item[]>([
    ...pages.filter((p) => p[0]).map(([id, name]) => ({ id: `page:${id}`, label: name, hint: "Page", go: `#${id}` })),
    { id: "act:connect", label: "Connect an account", hint: "Action", go: "#connect" },
    { id: "act:keys", label: "Create a client key", hint: "Action", go: "#keys" },
    { id: "act:quotas", label: "Check quotas", hint: "Action", go: "#accounts" },
    { id: "act:theme", label: "Toggle theme", hint: "Action", go: "", run: () => store.toggleTheme() },
    { id: "act:yaml", label: "Edit config.yaml", hint: "Action", go: "#config" },
    ...accounts.map((a) => ({ id: `acct:${a.id || a.name}`, label: credName(a), hint: "Account", go: `#accounts/${encodeURIComponent(a.id || a.name)}` })),
    ...combos.map((c: Data) => ({ id: `combo:${c.name}`, label: c.name, hint: "Combo", go: "#routing" })),
  ]);
  const shown = $derived(
    (() => {
      const q = query.trim().toLowerCase();
      const list = q ? items.filter((i) => `${i.label} ${i.hint}`.toLowerCase().includes(q)) : items;
      return list.slice(0, 12);
    })(),
  );
  $effect(() => {
    if (shown.length && active >= shown.length) active = 0;
  });

  export function show() {
    open = true;
    query = "";
    active = 0;
    tick().then(() => input?.focus());
  }
  export function hide() {
    open = false;
  }
  function choose(item: Item) {
    hide();
    if (item.run) item.run();
    else store.go(item.go.replace(/^#/, ""));
  }
  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(shown.length - 1, active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (shown[active]) choose(shown[active]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      hide();
    }
  }
  $effect(() => {
    if (open) untrack(() => tick().then(() => input?.focus()));
  });
</script>

{#if open}
  <div class="palette-backdrop" role="presentation" onclick={() => hide()} onkeydown={(e) => e.key === "Escape" && hide()}>
    <div
      class="palette window"
      role="dialog"
      aria-modal="true"
      aria-label="Quick jump"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
    >
      <label class="search grow"
        ><svg class="i" aria-hidden="true"><use href="#i-search" /></svg><span class="sr">Jump to</span><input
          bind:this={input}
          bind:value={query}
          onkeydown={key}
          placeholder="Jump to a page, account, combo or action…"
          aria-controls="palette-list"
        /></label
      >
      <ul class="list" id="palette-list" role="listbox">
        {#each shown as item, i (item.id)}
          <li>
            <button class="item palette-item" class:active={i === active} role="option" aria-selected={i === active} onclick={() => choose(item)} onmouseenter={() => (active = i)}>
              <span class="grow ellipsis">{item.label}</span><span class="legend">{item.hint}</span>
            </button>
          </li>
        {:else}
          <li class="state"><p>No matches.</p></li>
        {/each}
      </ul>
    </div>
  </div>
{/if}
