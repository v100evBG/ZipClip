<script lang="ts">
  import { Maximize, Pause, Play, Volume2, VolumeX } from "@lucide/svelte";
  import { onDestroy, onMount } from "svelte";
  import { src } from "./lib/app.svelte";
  import { ConvertedSource } from "./lib/converted";
  import { clock } from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import Zoom from "./Zoom.svelte";

  // The parent recreates this component for each file ({#key}), so the item never changes here.
  let { item, autoplay = false, muted = false, loop = false, zoomed = $bindable(false) }:
    { item: Item; autoplay?: boolean; muted?: boolean; loop?: boolean; zoomed?: boolean } = $props();

  let video: HTMLVideoElement, box: HTMLDivElement;
  let converted: ConvertedSource | null = null;
  let time = $state(0), duration = $state(0), paused = $state(true), waiting = $state(false), failed = $state(false), converting = $state(false);
  // svelte-ignore state_referenced_locally
  let quiet = $state(muted);

  function convert() {
    if (converted || failed) return;
    if (item.status === 2) { failed = true; return; }
    converting = true;
    converted = new ConvertedSource(video, item.id, item.duration, video.currentTime, () => { failed = true; converting = false; });
    if (autoplay) video.play().catch(() => {});
  }

  onMount(() => {
    duration = item.duration;
    video.muted = quiet;
    // For testing: localStorage.forceConvert = "1" behaves like a PC that can't play the file.
    if (localStorage.forceConvert) convert();
    else {
      video.src = src(item.path);
      if (autoplay) video.play().catch(() => {});
    }
  });
  onDestroy(() => {
    if (converted) converted.close();
    else { video.removeAttribute("src"); video.load(); }
  });

  // Without a codec Windows may still play just the sound, which shows up as a zero-sized picture.
  function metadata() {
    if (!converted && !video.videoWidth) return convert();
    if (Number.isFinite(video.duration)) duration = video.duration;
  }
  function trouble() {
    if (!video.getAttribute("src")) return;
    if (converted) failed = true;
    else convert();
  }
  const ready = () => { waiting = false; converting = false; };
  const toggle = () => (video.paused ? video.play().catch(() => {}) : video.pause());
  const seek = (to: number) => { time = Math.min(duration, Math.max(0, to)); video.currentTime = time; };

  function key(e: KeyboardEvent) {
    if (e.key !== " " || (e.target as HTMLElement).closest("input, select, button")) return;
    e.preventDefault();
    toggle();
  }
</script>

<svelte:window onkeydown={key} />

<div class="player" bind:this={box}>
  <div class="screen">
    <Zoom bind:zoomed>
      <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events -->
      <video bind:this={video} {loop} preload="metadata" onclick={() => !zoomed && toggle()} onloadedmetadata={metadata} onerror={trouble}
        ontimeupdate={() => (time = video.currentTime)} onplay={() => (paused = false)} onpause={() => (paused = true)}
        onwaiting={() => (waiting = true)} onplaying={ready} oncanplay={ready}></video>
    </Zoom>
    {#if failed}<p class="msg">{t("previewFailed")}</p>
    {:else if converting || waiting}<p class="msg small">{t("converting")}</p>{/if}
  </div>
  <div class="controls">
    <button onclick={toggle} disabled={failed} aria-label={t(paused ? "play" : "pause")} title={t(paused ? "play" : "pause")}>
      {#if paused}<Play size={19} fill="currentColor" />{:else}<Pause size={19} fill="currentColor" />{/if}
    </button>
    <span class="num">{clock(time)}</span>
    <input type="range" min="0" max={duration || 1} step="0.05" value={time} disabled={failed} aria-label={t("position")} aria-valuetext={clock(time)} oninput={(e) => seek(+e.currentTarget.value)} />
    <span class="num">{clock(duration)}</span>
    <button onclick={() => { quiet = !quiet; video.muted = quiet; }} aria-label={t(quiet ? "unmute" : "mute")} title={t(quiet ? "unmute" : "mute")}>
      {#if quiet}<VolumeX size={19} />{:else}<Volume2 size={19} />{/if}
    </button>
    <button onclick={() => (document.fullscreenElement ? document.exitFullscreen() : box.requestFullscreen())} aria-label={t("fullscreen")} title={t("fullscreen")}><Maximize size={18} /></button>
  </div>
</div>

<style>
  .player { width: 100%; height: 100%; min-height: 0; display: grid; grid-template-rows: minmax(0, 1fr) auto; background: #0b0c0e; color: #fff; border-radius: 9px; overflow: hidden; }
  .screen { position: relative; min-height: 0; }
  video { width: 100%; height: 100%; display: block; object-fit: contain; }
  .msg { position: absolute; inset: 0; margin: auto; height: fit-content; width: fit-content; max-width: 46ch; text-align: center; padding: 12px 18px; }
  .msg.small { background: rgb(0 0 0 / 0.72); border-radius: 8px; pointer-events: none; animation: late 0.5s step-end; }
  /* Short pauses don't need a message. */
  @keyframes late { from { visibility: hidden; } }
  .controls { display: flex; align-items: center; gap: 10px; padding: 6px 10px; background: #1a1c20; }
  .controls button { width: 36px; height: 36px; display: grid; place-items: center; border: 0; border-radius: 7px; background: none; }
  .controls button:hover:not(:disabled) { background: #33373e; }
  .controls button:focus-visible, .controls input:focus-visible { outline-color: #fff; }
  .controls input { flex: 1; min-width: 40px; accent-color: #fff; }
  .controls span { font-size: 13px; }
</style>
