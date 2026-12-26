<script lang="ts" generics="T extends { key: string | number; height: number }">
  import type { Snippet } from "svelte";
  /** A long list that only draws the rows on screen, so hundreds of clips stay quick. */
  let { rows, row, width = $bindable(0), tag = "div" }: { rows: T[]; row: Snippet<[T]>; width?: number; tag?: "div" | "ul" } = $props();
  const EXTRA = 500, STEP = 120;
  let top = $state(0), view = $state(800);

  let starts = $derived.by(() => {
    const out = new Array<number>(rows.length + 1);
    out[0] = 0;
    for (let i = 0; i < rows.length; i++) out[i + 1] = out[i] + rows[i].height;
    return out;
  });
  function find(y: number) {
    let lo = 0, hi = rows.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (starts[mid + 1] <= y) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }
  let first = $derived(find(top - EXTRA));
  let last = $derived(Math.min(rows.length, find(top + view + EXTRA) + 1));
</script>

<div class="scroll" bind:clientHeight={view} bind:clientWidth={width} onscroll={(e) => (top = Math.floor(e.currentTarget.scrollTop / STEP) * STEP)}>
  <div style:height="{starts[rows.length]}px">
    <svelte:element this={tag} class="rows" style:transform="translateY({starts[first] ?? 0}px)">
      {#each rows.slice(first, last) as r (r.key)}{@render row(r)}{/each}
    </svelte:element>
  </div>
</div>

<style>
  .scroll { height: 100%; min-height: 0; overflow-y: auto; }
  .rows { margin: 0; padding: 0; list-style: none; }
</style>
