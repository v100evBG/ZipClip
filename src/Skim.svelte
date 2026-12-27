<script lang="ts">
  import { onMount } from "svelte";
  import { src } from "./lib/app.svelte";
  import { clock } from "./lib/format";
  import type { Item } from "./lib/types";
  /** Silent preview on top of a thumbnail: `at` (0 to 1) is how far along the mouse is. */
  let { item, at }: { item: Item; at: number } = $props();
  let video: HTMLVideoElement, ready = $state(false);

  onMount(() => {
    const element = video;
    // Just passing over a clip shouldn't open its file.
    const timer = setTimeout(() => (element.src = src(item.path, item)), 120);
    return () => {
      clearTimeout(timer);
      element.removeAttribute("src");
      element.load();
    };
  });
  /** One jump at a time. When it is done, the next goes to wherever the mouse is by then. */
  function go() {
    if (!video?.videoWidth || video.seeking) return;
    const to = Math.min(video.duration - 0.1, at * video.duration);
    if (Math.abs(video.currentTime - to) > 0.05) video.currentTime = to;
    else ready = true;
  }
  $effect(() => { void at; go(); });
</script>

<!-- A video Windows can't play just keeps its thumbnail. -->
<!-- svelte-ignore a11y_media_has_caption -->
<video bind:this={video} class={{ ready }} crossorigin="anonymous" muted preload="metadata" onloadeddata={go} onseeked={() => { ready = true; go(); }}></video>
{#if ready}<i style:width="{at * 100}%"></i><span class="num">{clock(at * item.duration)}</span>{/if}

<style>
  video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; visibility: hidden; }
  .ready { visibility: visible; }
  i { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--accent); }
  span { position: absolute; right: 6px; bottom: 6px; padding: 1px 6px; border-radius: 4px; background: rgb(0 0 0 / 0.78); color: #fff; font-size: 12px; }
</style>
