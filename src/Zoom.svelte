<script lang="ts">
  import type { Snippet } from "svelte";
  /** Scroll to zoom around the pointer, drag to move, double-click to toggle, unless `ondouble` does something else. */
  let { children, zoomed = $bindable(false), ondouble }: { children: Snippet; zoomed?: boolean; ondouble?: () => void } = $props();
  let box: HTMLDivElement;
  let scale = $state(1), x = $state(0), y = $state(0), dragging = $state(false);
  $effect(() => { zoomed = scale > 1; });

  function set(next: number, cx: number, cy: number) {
    next = Math.min(8, Math.max(1, next));
    const r = box.getBoundingClientRect(), px = cx - r.left - r.width / 2, py = cy - r.top - r.height / 2;
    x = px - ((px - x) * next) / scale;
    y = py - ((py - y) * next) / scale;
    scale = next;
    clamp();
  }
  function clamp() {
    const mx = (box.clientWidth * (scale - 1)) / 2, my = (box.clientHeight * (scale - 1)) / 2;
    x = Math.min(mx, Math.max(-mx, x));
    y = Math.min(my, Math.max(-my, y));
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    set(scale * Math.exp(-e.deltaY / 400), e.clientX, e.clientY);
  }
  function down(e: PointerEvent) {
    if (scale === 1 || e.button) return;
    e.stopPropagation();
    dragging = true;
    box.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!dragging) return;
    x += e.movementX;
    y += e.movementY;
    clamp();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={["zoom", { dragging, can: scale > 1 }]} bind:this={box} onwheel={wheel} onpointerdown={down} onpointermove={move}
  onpointerup={() => (dragging = false)} onpointercancel={() => (dragging = false)} ondblclick={(e) => (scale === 1 && ondouble ? ondouble() : set(scale > 1 ? 1 : 2.5, e.clientX, e.clientY))}>
  <div class="inner" style:transform="translate({x}px, {y}px) scale({scale})">{@render children()}</div>
</div>

<style>
  .zoom { width: 100%; height: 100%; overflow: hidden; touch-action: none; }
  .inner { width: 100%; height: 100%; }
  .can { cursor: grab; }
  .dragging { cursor: grabbing; }
</style>
