<script lang="ts">
  import { ArrowUpRight, Check, Droplet, Square, Trash2, Type } from "@lucide/svelte";
  import { tick } from "svelte";
  import { clock } from "./lib/format";
  import { t } from "./lib/i18n";
  import { COLORS, type Kind, type Mark } from "./lib/marks";
  import type { Item } from "./lib/types";
  /** Adds drawings, changes the chosen one, and shows when each of them is on screen. */
  let { item, marks = $bindable(), selected = $bindable(), time, onseek, ondone }: { item: Item; marks: Mark[]; selected: number | null; time: number; onseek: (to: number) => void; ondone: () => void } = $props();

  const kinds = [["text", "mText", Type], ["arrow", "mArrow", ArrowUpRight], ["box", "mBox", Square], ["blur", "mBlur", Droplet]] as const;
  const names = { text: "mText", arrow: "mArrow", box: "mBox", blur: "mBlur" } as const;
  let mark = $derived(marks.find((m) => m.id === selected)), words = $state<HTMLTextAreaElement>();
  const SHORTEST = 0.2;
  const pct = (v: number) => `${(v / item.duration) * 100}%`;
  const change = (to: Partial<Mark>) => (marks = marks.map((m) => (m.id === selected ? { ...m, ...to } : m)));

  async function add(kind: Kind) {
    const start = Math.max(0, Math.min(time, item.duration - 1)), id = Math.max(0, ...marks.map((m) => m.id)) + 1;
    const place = { text: { x: 0.36, y: 0.12, w: 0, h: 0 }, arrow: { x: 0.32, y: 0.3, w: 0.14, h: 0.16 }, box: { x: 0.38, y: 0.35, w: 0.24, h: 0.3 }, blur: { x: 0.4, y: 0.4, w: 0.2, h: 0.2 } }[kind];
    marks = [...marks, { id, kind, ...place, start, end: Math.min(item.duration, start + 3), color: kind === "text" ? "#ffffff" : "#ff453a", size: kind === "text" ? 0.07 : 0.008, text: kind === "text" ? t("mText") : "" }];
    selected = id;
    await tick();
    if (kind === "text") words?.select();
  }
  function remove() {
    marks = marks.filter((m) => m.id !== selected);
    selected = null;
  }

  // Bars on the timeline: dragging one moves it in time, dragging its end changes how long it shows.
  let lanes = $state<HTMLDivElement>(), hold: { part: "start" | "end" | "all"; x: number; from: Mark } | null = null;
  function down(e: PointerEvent, m: Mark) {
    if (e.button) return;
    selected = m.id;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect(), edge = Math.min(9, r.width / 3);
    hold = { part: e.clientX - r.left < edge ? "start" : r.right - e.clientX < edge ? "end" : "all", x: e.clientX, from: { ...m } };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function moved(e: PointerEvent) {
    if (!hold || !lanes || Math.abs(e.clientX - hold.x) < 2) return;
    const { part, from } = hold, by = ((e.clientX - hold.x) / lanes.clientWidth) * item.duration;
    if (part === "start") change({ start: Math.max(0, Math.min(from.end - SHORTEST, from.start + by)) });
    else if (part === "end") change({ end: Math.min(item.duration, Math.max(from.start + SHORTEST, from.end + by)) });
    else {
      const go = Math.max(-from.start, Math.min(item.duration - from.end, by));
      change({ start: from.start + go, end: from.end + go });
    }
  }
  function up(m: Mark) {
    hold = null;
    // Shows what was changed.
    if (time < m.start || time > m.end) onseek(m.start);
  }
</script>

<div class="lanes" bind:this={lanes}>
  {#each marks as m (m.id)}
    <div class="lane">
      <button class={["bar", { on: m.id === selected }]} style:left={pct(m.start)} style:width={pct(m.end - m.start)} title="{m.kind === 'text' ? m.text : t(names[m.kind])}, {clock(m.start)} – {clock(m.end)}"
        onpointerdown={(e) => down(e, m)} onpointermove={moved} onpointerup={() => up(m)} onpointercancel={() => (hold = null)} onclick={(e) => { if (!e.detail) { selected = m.id; onseek(m.start); } }}>{m.kind === "text" ? m.text : t(names[m.kind])}</button>
    </div>
  {:else}<p class="dim">{t("mIntro")}</p>{/each}
  {#if marks.length}<i class="head" style:left={pct(time)}></i>{/if}
</div>

<div class="tools">
  {#each kinds as [kind, name, Icon] (kind)}<button class="btn" title={t("mAdd")} onclick={() => add(kind)}><Icon size={16} />{t(name)}</button>{/each}
  {#if mark}
    <i class="line"></i>
    {#if mark.kind === "text"}<textarea bind:this={words} rows="1" value={mark.text} maxlength="200" spellcheck="false" aria-label={t("mText")} title={t("mNewLine")} oninput={(e) => change({ text: e.currentTarget.value })} onkeydown={(e) => { e.stopPropagation(); if (e.key === "Escape") e.currentTarget.blur(); }}></textarea>{/if}
    {#if mark.kind !== "blur"}
      <span class="colors">{#each COLORS as c (c)}<button class={["dot", { on: mark.color === c }]} style:background={c} aria-label={c} aria-pressed={mark.color === c} onclick={() => change({ color: c })}></button>{/each}</span>
      {const [least, most] = $derived(mark.kind === "text" ? [0.03, 0.25] : [0.003, 0.025])}
      <input type="range" min={least} max={most} step="any" value={mark.size} style:--at="{((mark.size - least) / (most - least)) * 100}%" aria-label={t("size")} title={t("size")} oninput={(e) => change({ size: +e.currentTarget.value })} onpointerup={(e) => e.currentTarget.blur()} />
    {/if}
    <button class="btn" disabled={time > mark.end - SHORTEST} onclick={() => change({ start: time })}>{t("mFrom")}</button>
    <button class="btn" disabled={time < mark.start + SHORTEST} onclick={() => change({ end: time })}>{t("mUntil")}</button>
    <button class="btn plain" onclick={() => change({ start: 0, end: item.duration })}>{t("mAlways")}</button>
    <button class="btn plain icon del" aria-label={t("del")} title={t("del")} onclick={remove}><Trash2 size={16} /></button>
  {/if}
  <button class="btn on done" onclick={ondone}><Check size={16} />{t("drawDone")}</button>
</div>

<style>
  .lanes { position: relative; margin: 0 14px; min-height: 22px; max-height: 88px; overflow-y: auto; scrollbar-width: none; }
  .lane { position: relative; height: 22px; }
  .bar { position: absolute; top: 1px; height: 20px; min-width: 12px; padding: 0 9px; border: 1px solid var(--accent-line); border-radius: 5px; background: var(--accent-soft); font-size: 12px; line-height: 18px; text-align: left; overflow: hidden; white-space: nowrap; touch-action: none; cursor: grab; }
  .bar::before, .bar::after { content: ""; position: absolute; inset-block: 0; width: 7px; background: var(--accent-line); opacity: 0.45; cursor: ew-resize; }
  .bar::before { left: 0; }
  .bar::after { right: 0; }
  .bar.on { background: var(--accent); color: var(--on-accent); }
  .head { position: absolute; inset-block: 0; width: 2px; margin-left: -1px; background: var(--ink); pointer-events: none; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .line { width: 1px; height: 24px; background: var(--line); }
  textarea { width: 190px; height: 36px; padding: 7px 10px; border: 1px solid var(--ctl-line); border-radius: 7px; background: var(--ctl); color: inherit; font: inherit; resize: none; user-select: text; -webkit-user-select: text; }
  .colors { display: flex; gap: 5px; }
  .dot { width: 24px; height: 24px; padding: 0; border: 1px solid var(--ctl-line); border-radius: 50%; }
  .dot.on { outline: 2px solid var(--accent-line); outline-offset: 2px; }
  input { width: 90px; }
  .done { margin-left: auto; }
  @container (max-width: 640px) { .tools { gap: 5px; } .tools .btn { padding: 0 8px; } textarea { width: 130px; } input { width: 60px; } }
  .del { color: var(--bad); }
</style>
