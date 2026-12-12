<script lang="ts">
  // Inline SVG bars for token/cost/count share. Monochrome ink on the recessed panel, with a
  // hairline baseline; one bar per row, labelled at left, value at right. No chart library.
  let {
    rows,
    unit = "",
    max,
  }: { rows: { label: string; value: number; share?: number }[]; unit?: string; max?: number } = $props();
  const peak = $derived(max ?? Math.max(1, ...rows.map((r) => r.value)));
  const fmt = (n: number) => n.toLocaleString(undefined, { maximumFractionDigits: 2 });
</script>

<div class="bars" role="img" aria-label={rows.map((r) => `${r.label}: ${fmt(r.value)}${unit}`).join(", ")}>
  {#each rows as r (r.label)}
    <div class="bar-row">
      <span class="legend ellipsis">{r.label}</span>
      <span class="bar-track"><span class="bar-fill" style={`width:${Math.max(r.value > 0 ? 1 : 0, (r.value / peak) * 100).toFixed(1)}%`}></span></span>
      <span class="num">{fmt(r.value)}{unit}{r.share !== undefined ? ` · ${r.share}%` : ""}</span>
    </div>
  {:else}
    <p class="legend">No data.</p>
  {/each}
</div>
