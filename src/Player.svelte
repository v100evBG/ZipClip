<script lang="ts">
  import { Maximize, Pause, Play, Volume2, VolumeX } from "@lucide/svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { src } from "./lib/app.svelte";
  import { ConvertedSource } from "./lib/converted";
  import { clock } from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import Zoom from "./Zoom.svelte";

  // The parent recreates this component for each file ({#key}), so the item never changes here.
  let { item, autoplay = false, muted = false, loop = false, zoomed = $bindable(false), time = $bindable(0), range, gain = 1, mic = 1 }: {
    item: Item; autoplay?: boolean; muted?: boolean; loop?: boolean; zoomed?: boolean; time?: number;
    /** While trimming, playback stays inside this part and the trim timeline replaces the slider. */
    range?: { start: number; end: number };
    gain?: number;
    /** Level of a separate microphone track. */
    mic?: number;
  } = $props();

  let video: HTMLVideoElement, box: HTMLDivElement;
  let converted: ConvertedSource | null = null;
  let duration = $state(0), paused = $state(true), waiting = $state(false), failed = $state(false), converting = $state(false);
  // svelte-ignore state_referenced_locally
  let quiet = $state(muted);

  function convert() {
    if (converted || failed) return;
    if (item.status === 2) { failed = true; return; }
    converting = true;
    converted = new ConvertedSource(video, item.id, item.duration, video.currentTime, () => { failed = true; converting = false; });
    if (autoplay) video.play().catch(() => {});
  }

  // Players only play the first sound track, so a separate microphone plays from its own file, in step with the video.
  let voice: HTMLAudioElement | null = null, asked = false;
  $effect(() => {
    if (quiet || asked || item.audio_tracks < 2) return;
    asked = true;
    invoke<string>("microphone", { id: item.id }).then((path) => {
      if (!video) return;
      const audio = new Audio();
      audio.crossOrigin = "anonymous";
      audio.src = src(path, item);
      voice = audio;
      hasVoice = true;
      follow();
    }).catch(() => {});
  });
  let hasVoice = $state(false);
  function follow() {
    if (!voice || !video) return;
    voice.muted = quiet;
    if (Math.abs(voice.currentTime - video.currentTime) > 0.08) voice.currentTime = video.currentTime;
    const go = !video.paused && !video.seeking && video.readyState > 2;
    if (go && voice.paused) voice.play().catch(() => {});
    if (!go && !voice.paused) voice.pause();
  }

  onMount(() => {
    // Kept for closing: by then Svelte has already cleared `video`.
    const element = video;
    duration = item.duration;
    video.muted = quiet;
    // For testing: localStorage.forceConvert = "1" behaves like a PC that can't play the file.
    if (localStorage.forceConvert) convert();
    else {
      video.src = src(item.path, item);
      if (autoplay) video.play().catch(() => {});
    }
    return () => {
      if (converted) converted.close();
      else { element.removeAttribute("src"); element.load(); }
      voice?.pause();
      mixer?.context.close();
    };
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
  function toggle() {
    if (!video.paused) return video.pause();
    if (range && (video.currentTime < range.start - 0.05 || video.currentTime >= range.end - 0.05)) seek(range.start);
    video.play().catch(() => {});
  }
  export const pause = () => video?.pause();
  export const seek = (to: number) => { time = Math.min(duration, Math.max(0, to)); if (video) video.currentTime = time; };

  function tick() {
    if (!video) return;
    time = video.currentTime;
    follow();
    if (range && !video.paused && time >= range.end) {
      video.pause();
      video.currentTime = time = range.end;
    }
  }
  // The normal event only fires four times a second, too coarse to stop at the end handle.
  $effect(() => {
    if (paused) return;
    let frame = requestAnimationFrame(function next() { tick(); frame = requestAnimationFrame(next); });
    return () => cancelAnimationFrame(frame);
  });

  // Players can't go above 100%, so louder previews go through the browser's audio mixer.
  let mixer: { context: AudioContext; node: GainNode; out: AudioNode; voice?: GainNode } | null = null;
  $effect(() => {
    const micLevel = mic, withVoice = hasVoice;
    if (!mixer && gain === 1 && (micLevel === 1 || !withVoice)) return;
    if (!mixer) {
      const context = new AudioContext(), node = context.createGain(), limiter = context.createDynamicsCompressor();
      limiter.threshold.value = -1; limiter.knee.value = 0; limiter.ratio.value = 20; limiter.attack.value = 0.002;
      context.createMediaElementSource(video).connect(node).connect(limiter).connect(context.destination);
      mixer = { context, node, out: limiter };
    }
    mixer.node.gain.value = gain;
    if (withVoice && voice) {
      if (!mixer.voice) {
        mixer.voice = mixer.context.createGain();
        mixer.context.createMediaElementSource(voice).connect(mixer.voice).connect(mixer.out);
      }
      mixer.voice.gain.value = micLevel;
    }
    mixer.context.resume();
  });

  function key(e: KeyboardEvent) {
    if (e.key !== " " || (e.target as HTMLElement).closest("input, select, button, dialog")) return;
    e.preventDefault();
    toggle();
  }
</script>

<svelte:window onkeydown={key} />

<div class="player" bind:this={box}>
  <div class="screen">
    <Zoom bind:zoomed>
      <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events -->
      <video bind:this={video} crossorigin="anonymous" {loop} preload="metadata" onclick={() => !zoomed && toggle()} onloadedmetadata={metadata} onerror={trouble}
        ontimeupdate={tick} onplay={() => (paused = false)} onpause={() => { paused = true; follow(); }} onseeked={follow}
        onwaiting={() => { waiting = true; voice?.pause(); }} onplaying={() => { ready(); follow(); }} oncanplay={ready}></video>
    </Zoom>
    {#if failed}<p class="msg">{t("previewFailed")}</p>
    {:else if converting || waiting}<p class="msg small">{t("converting")}</p>{/if}
  </div>
  <div class="controls">
    <button onclick={toggle} disabled={failed} aria-label={t(paused ? "play" : "pause")} title={t(paused ? "play" : "pause")}>
      {#if paused}<Play size={19} fill="currentColor" />{:else}<Pause size={19} fill="currentColor" />{/if}
    </button>
    <span class="num">{clock(time)}</span>
    {#if range}<span class="gap"></span>{:else}<input type="range" min="0" max={duration || 1} step="0.05" value={time} style:--at="{time / (duration || 1) * 100}%" disabled={failed} aria-label={t("position")} aria-valuetext={clock(time)} oninput={(e) => seek(+e.currentTarget.value)} />
    <span class="num">{clock(duration)}</span>{/if}
    <button onclick={() => { quiet = !quiet; video.muted = quiet; follow(); }} aria-label={t(quiet ? "unmute" : "mute")} title={t(quiet ? "unmute" : "mute")}>
      {#if quiet}<VolumeX size={19} />{:else}<Volume2 size={19} />{/if}
    </button>
    <button onclick={() => (document.fullscreenElement ? document.exitFullscreen() : box.requestFullscreen())} aria-label={t("fullscreen")} title={t("fullscreen")}><Maximize size={18} /></button>
  </div>
</div>

<style>
  .player { width: 100%; height: 100%; min-height: 0; display: grid; grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); background: #0b0c0e; color: #fff; border-radius: 9px; overflow: hidden; }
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
  .controls input { flex: 1; width: 0; min-width: 40px; --from: #fff; --rest: #fff; --knob: #fff; }
  .controls span { font-size: 13px; }
  .gap { flex: 1; }
</style>
