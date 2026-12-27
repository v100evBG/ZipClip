<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, onMount } from "svelte";
  import { clock } from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Highlight, Item } from "./lib/types";

  let { item, start = $bindable(), end = $bindable(), time, highlight, onseek }:
    { item: Item; start: number; end: number; time: number; /** A suggested part, marked on the pictures. */ highlight: Highlight | null; /** `head` is true when only the position moves and not one of the handles. */
      onseek: (to: number, head: boolean) => void } = $props();

  const COUNT = 12, SHORTEST = 0.5;
  let bar: HTMLDivElement;
  let pictures = $state<(string | null)[]>(Array(COUNT).fill(null));
  let holding = $state<"start" | "end" | "head" | null>(null);
  let alive = true;
  const pct = (v: number) => `${(v / item.duration) * 100}%`;

  onMount(() => {
    // Two at a time, so the video itself starts without delay.
    const todo = [...Array(COUNT).keys()];
    const work = async () => {
      for (let i = todo.shift(); i !== undefined && alive; i = todo.shift()) {
        try {
          const data = await invoke<ArrayBuffer>("strip_frame", { id: item.id, at: ((i + 0.5) / COUNT) * item.duration });
          const url = URL.createObjectURL(new Blob([data], { type: "image/jpeg" }));
          if (alive) pictures[i] = url;
          else URL.revokeObjectURL(url);
        } catch { /* a missing picture only leaves a dark gap */ }
      }
    };
    work();
    work();
  });
  onDestroy(() => {
    alive = false;
    for (const p of pictures) if (p) URL.revokeObjectURL(p);
  });

  function set(which: "start" | "end", to: number) {
    const least = Math.min(SHORTEST, item.duration);
    if (which === "start") start = Math.max(0, Math.min(to, end - least));
    else end = Math.min(item.duration, Math.max(to, start + least));
    onseek(which === "start" ? start : end, false);
  }
  function at(e: PointerEvent) {
    const r = bar.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * item.duration;
  }
  function down(e: PointerEvent) {
    if (e.button) return;
    const handle = (e.target as HTMLElement).closest<HTMLElement>("[data-handle]");
    holding = (handle?.dataset.handle as "start" | "end") ?? "head";
    bar.setPointerCapture(e.pointerId);
    handle?.focus();
    move(e);
  }
  function move(e: PointerEvent) {
    if (!holding) return;
    if (holding === "head") onseek(at(e), true);
    else set(holding, at(e));
  }
  function key(e: KeyboardEvent, which: "start" | "end") {
    const by = { ArrowLeft: -0.1, ArrowRight: 0.1, PageDown: -1, PageUp: 1 }[e.key];
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    set(which, (which === "start" ? start : end) + by);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="bar" bind:this={bar} onpointerdown={down} onpointermove={move} onpointerup={() => (holding = null)} onpointercancel={() => (holding = null)}>
  <div class="strip">{#each pictures as p, i (i)}<span style:background-image={p ? `url(${p})` : null}></span>{/each}</div>
  <i class="cut" style:left="0" style:width={pct(start)}></i>
  <i class="cut" style:right="0" style:width={pct(item.duration - end)}></i>
  <i class="frame" style:left={pct(start)} style:right={pct(item.duration - end)}></i>
  {#if highlight}<i class="best" style:left={pct(highlight.start)} style:width={pct(highlight.end - highlight.start)}></i>{/if}
  <i class="head" style:left={pct(time)}></i>
  {#each [["start", start], ["end", end]] as const as [which, value] (which)}
    <div class={["handle", which]} data-handle={which} style:left={pct(value)} role="slider" tabindex="0" aria-label={t(which === "start" ? "startHandle" : "endHandle")}
      aria-valuemin="0" aria-valuemax={item.duration} aria-valuenow={value} aria-valuetext={clock(value)} onkeydown={(e) => key(e, which)}>
      {#if holding === which}<b class="num">{clock(value)}<small>.{Math.floor((value % 1) * 10)}</small></b>{/if}
    </div>
  {/each}
</div>

<style>
  /* Side margins leave room for the handles, which sit outside the kept part. */
  .bar { position: relative; height: 62px; margin: 0 14px; touch-action: none; }
  .strip { position: absolute; inset: 3px 0; display: flex; overflow: hidden; background: #0b0c0e; border-radius: 4px; }
  .strip span { flex: 1; background: center / cover; }
  .cut { position: absolute; top: 3px; bottom: 3px; background: rgb(8 9 11 / 0.72); }
  .frame { position: absolute; inset-block: 0; border-block: 3px solid var(--accent); }
  .best { position: absolute; inset-block: 3px; border: 2px dashed #fff; border-radius: 4px; background: color-mix(in srgb, var(--accent) 38%, transparent); box-shadow: 0 0 0 1px rgb(0 0 0 / 0.55); pointer-events: none; }
  .head { position: absolute; inset-block: 3px; width: 2px; margin-left: -1px; background: #fff; box-shadow: 0 0 2px rgb(0 0 0 / 0.8); pointer-events: none; }
  .handle { position: absolute; top: 0; bottom: 0; width: 14px; background: var(--accent); cursor: ew-resize; display: grid; place-items: center; }
  /* A larger grab area than what you see. */
  .handle::before { content: ""; position: absolute; inset: -4px -8px; }
  .handle::after { content: ""; width: 2px; height: 20px; border-radius: 1px; background: var(--on-accent); }
  .start { transform: translateX(-100%); border-radius: 6px 0 0 6px; }
  .end { border-radius: 0 6px 6px 0; }
  .handle b { position: absolute; bottom: calc(100% + 5px); padding: 2px 8px; border-radius: 5px; background: var(--ink); color: var(--bg); font-size: 13px; }
  small { font-size: inherit; opacity: 0.75; }
</style>
