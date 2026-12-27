<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { t } from "./lib/i18n";
  import { trackKind } from "./lib/format";
  import type { Highlight, Item } from "./lib/types";
  /** How loud each sound track is over time, in line with the trim timeline above it. */
  let { item, start, end, time, onseek, onhighlight }: { item: Item; start: number; end: number; time: number; onseek: (to: number) => void; /** Told which part stands out, if any. */ onhighlight: (part: Highlight | null) => void } = $props();

  let shapes = $state.raw<string[]>([]), failed = $state(false), holding = false;
  const pct = (v: number) => `${(v / item.duration) * 100}%`;
  const shape = (levels: number[]) => `M0 255 ${levels.map((v, i) => `L${i} ${255 - v} L${i + 1} ${255 - v}`).join(" ")} L${levels.length} 255 Z`;
  onMount(() => {
    let alive = true;
    invoke<{ graphs: number[][]; highlight: Highlight | null }>("loudness", { id: item.id })
      .then(({ graphs, highlight }) => { if (alive) { shapes = graphs.map(shape); onhighlight(highlight); } })
      .catch(() => { if (alive) failed = true; });
    return () => { alive = false; };
  });
  function seek(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    onseek(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * item.duration);
  }
  function down(e: PointerEvent) {
    if (e.button) return;
    holding = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    seek(e);
  }
</script>

{#if !failed}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class={["loud", { many: item.audio_tracks > 2 }]} title={t("loudness")} onpointerdown={down} onpointermove={(e) => holding && seek(e)} onpointerup={() => (holding = false)} onpointercancel={() => (holding = false)}>
    {#each Array(Math.min(3, item.audio_tracks)) as _, i (i)}
      <div class="track">
        {#if shapes[i]}<svg viewBox="0 0 600 255" preserveAspectRatio="none" aria-hidden="true"><path d={shapes[i]} /></svg>{/if}
        {#if item.audio_tracks > 1}<small>{t(({ game: "trackGame", chat: "trackChat", mic: "trackMic" } as const)[trackKind(item, i)])}</small>{/if}
      </div>
    {/each}
    <i class="cut" style:left="0" style:width={pct(start)}></i>
    <i class="cut" style:right="0" style:width={pct(item.duration - end)}></i>
    <i class="head" style:left={pct(time)}></i>
  </div>
{/if}

<style>
  .loud { position: relative; display: grid; gap: 3px; margin: 0 14px; touch-action: none; }
  .track { position: relative; height: 30px; border-radius: 4px; overflow: hidden; background: var(--side); }
  svg { width: 100%; height: 100%; display: block; }
  path { fill: var(--accent-line); }
  small { position: absolute; left: 4px; top: 3px; padding: 0 6px; border-radius: 4px; background: var(--bg); font-size: 11px; opacity: 0.88; }
  .cut { position: absolute; inset-block: 0; background: var(--bg); opacity: 0.72; pointer-events: none; }
  .head { position: absolute; inset-block: 0; width: 2px; margin-left: -1px; background: var(--ink); pointer-events: none; }
  .many .track { height: 20px; }
  .many small { top: 1px; line-height: 18px; }
  @media (max-height: 720px) { .track, .many .track { height: 18px; } small { top: 0; line-height: 18px; } }
</style>
