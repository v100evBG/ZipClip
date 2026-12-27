<script lang="ts">
  import { t } from "./lib/i18n";
  import { area, BLUR, render, type Mark } from "./lib/marks";
  import type { Item } from "./lib/types";
  /** The drawings on top of the video, where they can be moved and resized while editing. */
  let { item, marks = $bindable(), selected = $bindable(), time, editing }: { item: Item; marks: Mark[]; selected: number | null; time: number; editing: boolean } = $props();

  let width = $state(0), height = $state(0), layer = $state<HTMLDivElement>();
  // The video keeps its shape, so there can be empty space around it.
  let scale = $derived(Math.min(width / item.width, height / item.height) || 0);
  let W = $derived(item.width * scale), H = $derived(item.height * scale);
  const visible = (m: Mark) => time >= m.start - 0.001 && time <= m.end + 0.001;
  // Blurs lie below everything else, the same as in a saved video.
  let shown = $derived(W > 0 ? marks.filter((m) => visible(m) || (editing && m.id === selected)).sort((a, b) => +(b.kind === "blur") - +(a.kind === "blur")) : []);

  function picture(canvas: HTMLCanvasElement, m: Mark) {
    $effect(() => {
      const at = render(canvas, m, W, H);
      if (at) Object.assign(canvas.style, { left: `${at.x}px`, top: `${at.y}px`, width: `${at.w}px`, height: `${at.h}px` });
    });
  }

  type Grip = "move" | "tail" | "tip" | "nw" | "ne" | "sw" | "se" | "size";
  let hold: { grip: Grip; x: number; y: number; from: Mark } | null = null;
  const change = (id: number, to: Partial<Mark>) => (marks = marks.map((m) => (m.id === id ? { ...m, ...to } : m)));
  const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  function down(e: PointerEvent, m: Mark, grip: Grip) {
    if (e.button) return;
    // Otherwise a zoomed video would move, and a click would pause it.
    e.stopPropagation();
    selected = m.id;
    hold = { grip, x: e.clientX, y: e.clientY, from: { ...m } };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function moved(e: PointerEvent) {
    if (!hold || !layer) return;
    const { grip, from: m } = hold, r = layer.getBoundingClientRect();
    const dx = (e.clientX - hold.x) / r.width, dy = (e.clientY - hold.y) / r.height;
    if (grip === "move") {
      // At least a bit of it always stays in the picture.
      const a = area(m, 1, 1), text = m.kind === "text";
      const [w, h] = text ? [area(m, W, H).w / W, area(m, W, H).h / H] : [a.w, a.h], [left, top] = text ? [m.x, m.y] : [a.x, a.y];
      const nx = clamp(left + dx, 0.03 - w, 0.97) - left, ny = clamp(top + dy, 0.03 - h, 0.97) - top;
      change(m.id, { x: m.x + nx, y: m.y + ny });
    } else if (grip === "tip") change(m.id, { w: clamp(m.x + m.w + dx) - m.x, h: clamp(m.y + m.h + dy) - m.y });
    else if (grip === "tail") {
      const x = clamp(m.x + dx), y = clamp(m.y + dy);
      change(m.id, { x, y, w: m.x + m.w - x, h: m.y + m.h - y });
    } else if (grip === "size") {
      const { h } = area(m, W, H);
      change(m.id, { size: clamp(m.size * (1 + (dy * H) / h), 0.025, 0.4) });
    } else {
      const least = 0.02;
      let [l, t2, ri, b] = [m.x, m.y, m.x + m.w, m.y + m.h];
      if (grip.includes("w")) l = clamp(l + dx, 0, ri - least); else ri = clamp(ri + dx, l + least, 1);
      if (grip.includes("n")) t2 = clamp(t2 + dy, 0, b - least); else b = clamp(b + dy, t2 + least, 1);
      change(m.id, { x: l, y: t2, w: ri - l, h: b - t2 });
    }
  }
  function key(e: KeyboardEvent, m: Mark) {
    const by = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!by && e.key !== "Delete") return;
    e.preventDefault();
    e.stopPropagation();
    if (by) change(m.id, { x: clamp(m.x + by[0] * 0.005, -0.9, 0.97), y: clamp(m.y + by[1] * 0.005, -0.9, 0.97) });
    else { marks = marks.filter((o) => o.id !== m.id); selected = null; }
  }
  const names = { text: "mText", arrow: "mArrow", box: "mBox", blur: "mBlur" } as const;
  function grips(m: Mark): [Grip, number, number][] {
    if (m.kind === "arrow") return [["tail", m.x * W, m.y * H], ["tip", (m.x + m.w) * W, (m.y + m.h) * H]];
    const a = area(m, W, H);
    if (m.kind === "text") return [["size", a.x + a.w, a.y + a.h]];
    return [["nw", a.x, a.y], ["ne", a.x + a.w, a.y], ["sw", a.x, a.y + a.h], ["se", a.x + a.w, a.y + a.h]];
  }
</script>

<div class="fill" bind:clientWidth={width} bind:clientHeight={height}>
  <div class="layer" bind:this={layer} style:width="{W}px" style:height="{H}px">
    {#each shown as m (m.id)}
      {const a = $derived(area(m, W, H))}
      <div class={["mark", { faint: !visible(m) }]}>
        {#if m.kind === "blur"}<div class="blur" style:left="{a.x}px" style:top="{a.y}px" style:width="{a.w}px" style:height="{a.h}px" style:backdrop-filter="blur({H * BLUR}px)"></div>
        {:else}<canvas {@attach (c) => picture(c, m)}></canvas>{/if}
      </div>
    {/each}
    {#if editing}
      {#each shown as m (m.id)}
        {const a = $derived(area(m, W, H))}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class={["body", { on: m.id === selected }]} style:left="{a.x - 5}px" style:top="{a.y - 5}px" style:width="{a.w + 10}px" style:height="{a.h + 10}px" role="button" tabindex="0" aria-label={t(names[m.kind])}
          onpointerdown={(e) => down(e, m, "move")} onpointermove={moved} onpointerup={() => (hold = null)} onpointercancel={() => (hold = null)} ondblclick={(e) => e.stopPropagation()} onkeydown={(e) => key(e, m)}></div>
      {/each}
      {#each shown.filter((m) => m.id === selected) as m (m.id)}
        {#each grips(m) as [grip, x, y] (grip)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <i class={["grip", grip]} style:left="{x}px" style:top="{y}px" onpointerdown={(e) => down(e, m, grip)} onpointermove={moved} onpointerup={() => (hold = null)} onpointercancel={() => (hold = null)}></i>
        {/each}
      {/each}
    {/if}
  </div>
</div>

<style>
  .fill { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: none; }
  .layer { position: relative; overflow: hidden; }
  canvas, .blur, .body, .grip { position: absolute; }
  .mark { display: contents; }
  .faint > * { opacity: 0.4; }
  .body { pointer-events: auto; cursor: move; outline: 1px dashed transparent; touch-action: none; }
  .body:hover { outline-color: rgb(255 255 255 / 0.7); }
  .body.on { outline: 1px dashed #fff; box-shadow: 0 0 0 1px rgb(0 0 0 / 0.5); }
  .grip { width: 14px; height: 14px; margin: -7px; border: 2px solid #fff; border-radius: 50%; background: var(--accent); box-shadow: 0 0 3px rgb(0 0 0 / 0.8); pointer-events: auto; touch-action: none; cursor: nwse-resize; }
  .grip::before { content: ""; position: absolute; inset: -7px; }
  .ne, .sw { cursor: nesw-resize; }
  .tail, .tip { cursor: crosshair; }
</style>
