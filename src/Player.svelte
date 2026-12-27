<script lang="ts">
  import { FastForward, Maximize, Minimize, Pause, Play, Rewind, StepBack, StepForward, Volume2, VolumeX } from "@lucide/svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, type Snippet } from "svelte";
  import { app, src } from "./lib/app.svelte";
  import { ConvertedSource } from "./lib/converted";
  import { clock, trackKind } from "./lib/format";
  import { t } from "./lib/i18n";
  import { playback, setMuted, setVolume, SPEEDS, stage, toggleFull, wake } from "./lib/playback.svelte";
  import type { Item } from "./lib/types";
  import Zoom from "./Zoom.svelte";

  // The parent recreates this component for each file ({#key}), so the item never changes here.
  let { item, autoplay = false, review = false, loop = false, zoomed = $bindable(false), time = $bindable(0), range, gain = 1, mic = 1, chat = 1, overlay, arrows = false, mini = false }: {
    item: Item; autoplay?: boolean; /** In Keep or delete, which has its own sound switch. */ review?: boolean; loop?: boolean; zoomed?: boolean; time?: number;
    /** While trimming, playback stays inside this part and the trim timeline replaces the slider, except in full screen. */
    range?: { start: number; end: number };
    gain?: number;
    /** Levels of a separate microphone and voice chat. */
    mic?: number; chat?: number;
    /** Goes on top of the picture and zooms with it. */
    overlay?: Snippet;
    /** Lets the arrow, Home, End and number keys move through the video. In full screen they always do. */
    arrows?: boolean;
    /** Fewer buttons, for small places. Full screen always has them all. */
    mini?: boolean;
  } = $props();

  let video: HTMLVideoElement, box: HTMLDivElement;
  let converted: ConvertedSource | null = null;
  let duration = $state(0), paused = $state(true), waiting = $state(false), failed = $state(false), converting = $state(false);
  let quiet = $derived(review ? playback.reviewMuted : playback.muted);

  function convert() {
    if (converted || failed) return;
    if (item.status === 2) { failed = true; return; }
    converting = true;
    converted = new ConvertedSource(video, item.id, item.duration, video.currentTime || range?.start || 0, () => { failed = true; converting = false; });
    if (autoplay) video.play().catch(() => {});
  }

  // Players only play the first sound track, so separate voices play from their own files, in step with the video.
  let voices: { audio: HTMLAudioElement; kind: string }[] = [], asked = false, voiceCount = $state(0);
  $effect(() => {
    if (quiet || asked || item.audio_tracks < 2) return;
    asked = true;
    // One after another, because only one is copied out at a time.
    (async () => {
      for (let track = 1; track < item.audio_tracks; track++) {
        const path = await invoke<string>("voice", { id: item.id, track });
        if (!video) return;
        const audio = new Audio();
        audio.crossOrigin = "anonymous";
        audio.src = src(path, item);
        voices.push({ audio, kind: trackKind(item, track) });
        voiceCount = voices.length;
        follow();
      }
    })().catch(() => {});
  });
  const hush = () => { for (const { audio } of voices) audio.pause(); };
  function follow() {
    if (!video) return;
    const go = !video.paused && !video.seeking && video.readyState > 2;
    for (const { audio } of voices) {
      audio.muted = quiet;
      audio.volume = playback.volume;
      audio.playbackRate = playback.rate;
      if (Math.abs(audio.currentTime - video.currentTime) > 0.08 * Math.max(1, playback.rate)) audio.currentTime = video.currentTime;
      if (go && audio.paused) audio.play().catch(() => {});
      if (!go && !audio.paused) audio.pause();
    }
  }

  $effect(() => {
    video.muted = quiet;
    video.volume = playback.volume;
    // Opening a file goes back to the default speed, so that has to change too.
    video.defaultPlaybackRate = video.playbackRate = playback.rate;
    follow();
  });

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
      hush();
      release();
      clearTimeout(hintTimer);
      mixer?.context.close();
    };
  });

  // Without a codec Windows may still play just the sound, which shows up as a zero-sized picture.
  function metadata() {
    if (!converted && !video.videoWidth) return convert();
    if (Number.isFinite(video.duration)) duration = video.duration;
    // A remembered trim plays from its start.
    if (!converted && range?.start && !video.currentTime) seek(range.start);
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
  let mixer: { context: AudioContext; node: GainNode; out: AudioNode; voices: GainNode[] } | null = null;
  $effect(() => {
    const levels: Record<string, number> = { mic, chat, game: gain }, ready = voiceCount;
    if (!mixer && gain === 1 && !voices.some((v) => levels[v.kind] !== 1)) return;
    if (!mixer) {
      const context = new AudioContext(), node = context.createGain(), limiter = context.createDynamicsCompressor();
      limiter.threshold.value = -1; limiter.knee.value = 0; limiter.ratio.value = 20; limiter.attack.value = 0.002;
      context.createMediaElementSource(video).connect(node).connect(limiter).connect(context.destination);
      mixer = { context, node, out: limiter, voices: [] };
    }
    mixer.node.gain.value = gain;
    for (let i = 0; i < ready; i++) {
      if (!mixer.voices[i]) {
        mixer.voices[i] = mixer.context.createGain();
        mixer.context.createMediaElementSource(voices[i].audio).connect(mixer.voices[i]).connect(mixer.out);
      }
      mixer.voices[i].gain.value = levels[voices[i].kind];
    }
    mixer.context.resume();
  });

  // Full screen hides the trim timeline, so there the slider covers just the part being kept.
  let from = $derived(stage.full && range ? range.start : 0);
  let to = $derived(stage.full && range ? range.end : duration);
  let small = $derived(mini && !stage.full);
  let hidden = $derived(stage.full && stage.idle && !paused);
  let slider = $state<HTMLInputElement>(), hover = $state<{ x: number; time: number } | null>(null);
  function point(e: PointerEvent) {
    // The knob is 16 px wide and never sticks out past the ends.
    const r = slider!.getBoundingClientRect(), at = Math.min(1, Math.max(0, (e.clientX - r.left - 8) / (r.width - 16)));
    hover = { x: 8 + at * (r.width - 16), time: at * (to - from) };
  }

  /** Says briefly what a key or button just did. */
  let hint = $state(""), hintTimer = 0;
  export function say(text: string) {
    hint = text;
    clearTimeout(hintTimer);
    hintTimer = window.setTimeout(() => (hint = ""), 900);
    wake();
  }
  function skip(by: number) {
    if (failed) return;
    seek(Math.min(to, Math.max(from, video.currentTime + by)));
    say(`${by > 0 ? "+" : "−"}${Math.abs(by)} s`);
  }
  let holdTimer = 0;
  function hold(e: PointerEvent, run: () => void) {
    if (e.button) return;
    run();
    holdTimer = window.setTimeout(function again() { run(); holdTimer = window.setTimeout(again, 150); }, 450);
  }
  const release = () => clearTimeout(holdTimer);
  /** Aims for the middle of the next or previous frame, so rounding never shows the same one twice. */
  function frame(by: number) {
    if (failed) return;
    const fps = item.fps || 60;
    video.pause();
    seek(Math.min(to, Math.max(from, (Math.floor(video.currentTime * fps + 0.01) + by + 0.5) / fps)));
    wake();
  }
  const moves = [
    ["back10", "J", Rewind, () => skip(-10), "skip"], ["frameBack", ",", StepBack, () => frame(-1), "frame"],
    ["frameForward", ".", StepForward, () => frame(1), "frame"], ["forward10", "L", FastForward, () => skip(10), "skip"],
  ] as const;
  const speedName = (rate: number) => `${rate.toLocaleString(app.region)}×`;
  function speed(rate: number) {
    playback.rate = rate;
    say(speedName(rate));
  }
  const faster = (by: number) => speed(SPEEDS[Math.min(SPEEDS.length - 1, Math.max(0, SPEEDS.indexOf(playback.rate) + by))]);
  function volume(level: number) {
    setVolume(level);
    setMuted(review, playback.volume === 0);
  }
  function louder(by: number) {
    volume((quiet ? 0 : playback.volume) + by);
    say(`${t("volume")} ${Math.round(playback.volume * 100)}%`);
  }
  function mute() {
    setMuted(review, !quiet);
    if (!quiet && !playback.volume) setVolume(0.5);
    wake();
  }

  let lastRepeat = 0;
  function key(e: KeyboardEvent) {
    const at = e.target as HTMLElement;
    if (e.ctrlKey || e.altKey || e.metaKey || document.querySelector("dialog[open]")) return;
    if (at !== slider && at.closest("input, select, textarea")) return;
    if (e.code === "Space" && at.closest("button")) return;
    const move = arrows || stage.full || at === slider;
    // By place on the keyboard, so they also work while typing in Bulgarian.
    const actions: Record<string, (() => void) | false> = {
      Space: toggle, KeyK: toggle, KeyJ: () => skip(-10), KeyL: () => skip(10), KeyM: mute,
      KeyF: () => toggleFull(box), F11: () => toggleFull(box),
      Comma: () => (e.shiftKey ? faster(-1) : frame(-1)), Period: () => (e.shiftKey ? faster(1) : frame(1)),
      ArrowLeft: move && (() => skip(-5)), ArrowRight: move && (() => skip(5)),
      ArrowUp: move && (() => louder(0.1)), ArrowDown: move && (() => louder(-0.1)),
      Home: move && (() => { seek(from); wake(); }), End: move && (() => { seek(to); wake(); }),
    };
    const digit = /^Digit(\d)$/.exec(e.code);
    const action = digit ? move && !e.shiftKey && (() => { seek(from + (+digit[1] / 10) * (to - from)); wake(); }) : actions[e.code];
    if (!action) return;
    e.preventDefault();
    if (e.repeat) {
      // A held key repeats faster than a video can follow. Play, mute and full screen shouldn't flicker at all.
      if (/^(Space|Key[KMF]|F11)$/.test(e.code) || e.timeStamp - lastRepeat < 100) return;
      lastRepeat = e.timeStamp;
    }
    action();
  }
</script>

<svelte:window onkeydown={key} />

<div class={["player", { full: stage.full, hidden }]} bind:this={box}>
  <div class="screen">
    <Zoom bind:zoomed ondouble={() => toggleFull(box)}>
      <!-- svelte-ignore a11y_media_has_caption, a11y_click_events_have_key_events -->
      <video bind:this={video} crossorigin="anonymous" {loop} preload="metadata" onclick={() => !zoomed && toggle()} onloadedmetadata={metadata} onerror={trouble}
        ontimeupdate={tick} onplay={() => (paused = false)} onpause={() => { paused = true; follow(); }} onseeked={follow}
        onwaiting={() => { waiting = true; hush(); }} onplaying={() => { ready(); follow(); }} oncanplay={ready}></video>
      {@render overlay?.()}
    </Zoom>
    {#if failed}<p class="msg">{t("previewFailed")}</p>
    {:else if converting || waiting}<p class="msg small">{t("converting")}</p>{/if}
  </div>
  {#if hint}<p class="hint num" aria-hidden="true">{hint}</p>{/if}
  <!-- Clicking a button doesn't move the focus there, so the space bar keeps meaning play and pause. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="controls" data-stay onmousedown={(e) => { if ((e.target as HTMLElement).closest("button")) e.preventDefault(); }}>
    <button onclick={toggle} disabled={failed} aria-label={t(paused ? "play" : "pause")} title="{t(paused ? 'play' : 'pause')} (Space)">
      {#if paused}<Play size={19} fill="currentColor" />{:else}<Pause size={19} fill="currentColor" />{/if}
    </button>
    {#if !small}{#each moves as [name, letter, Icon, run, kind] (name)}
      <button class={kind} disabled={failed} aria-label={t(name)} title="{t(name)} ({letter}). {t('holdSkip')}" onpointerdown={(e) => hold(e, run)} onpointerup={release} onpointerleave={release} onpointercancel={release}
        onclick={(e) => { if (!e.detail) run(); }}><Icon size={19} fill="currentColor" /></button>
    {/each}{/if}
    <span class="num">{clock(time - from)}</span>
    {#if range && !stage.full}<span class="gap"></span>{:else}
      <div class="seek">
        <input type="range" bind:this={slider} min="0" max={to - from || 1} step="any" value={time - from} style:--at="{(time - from) / (to - from || 1) * 100}%" disabled={failed} aria-label={t("position")} aria-valuetext={clock(time - from)}
          oninput={(e) => seek(from + +e.currentTarget.value)} onpointermove={point} onpointerleave={() => (hover = null)} onpointerup={(e) => e.currentTarget.blur()} />
        {#if hover}<b class="num" style:left="{hover.x}px">{clock(hover.time)}</b>{/if}
      </div>
      {#if !small}<span class="num total">{clock(to - from)}</span>{/if}
    {/if}
    {#if !small}<select value={playback.rate} disabled={failed} aria-label={t("speed")} title="{t('speed')} (< >)" onchange={(e) => { speed(+e.currentTarget.value); e.currentTarget.blur(); }}>
      {#each SPEEDS as rate (rate)}<option value={rate}>{speedName(rate)}</option>{/each}
    </select>{/if}
    <button onclick={mute} aria-label={t(quiet ? "unmute" : "mute")} title="{t(quiet ? 'unmute' : 'mute')} (M)">
      {#if quiet || !playback.volume}<VolumeX size={19} />{:else}<Volume2 size={19} />{/if}
    </button>
    {#if !small}<input class="volume" type="range" min="0" max="1" step="0.05" value={quiet ? 0 : playback.volume} style:--at="{quiet ? 0 : playback.volume * 100}%" aria-label={t("volume")} title={t("volume")}
      oninput={(e) => volume(+e.currentTarget.value)} onpointerup={(e) => e.currentTarget.blur()} />{/if}
    <button onclick={() => toggleFull(box)} aria-label={t(stage.full ? "exitFull" : "fullscreen")} title="{t(stage.full ? 'exitFull' : 'fullscreen')} (F)">{#if stage.full}<Minimize size={18} />{:else}<Maximize size={18} />{/if}</button>
  </div>
</div>

<style>
  .player { position: relative; container-type: inline-size; width: 100%; height: 100%; min-height: 0; display: grid; grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); background: #0b0c0e; color: #fff; border-radius: 9px; overflow: hidden; }
  .screen { position: relative; min-height: 0; }
  video { width: 100%; height: 100%; display: block; object-fit: contain; }
  .msg { position: absolute; inset: 0; margin: auto; height: fit-content; width: fit-content; max-width: 46ch; text-align: center; padding: 12px 18px; }
  .msg.small { background: rgb(0 0 0 / 0.72); border-radius: 8px; pointer-events: none; animation: late 0.5s step-end; }
  /* Short pauses don't need a message. */
  @keyframes late { from { visibility: hidden; } }
  .hint { position: absolute; top: 9%; left: 50%; transform: translateX(-50%); padding: 6px 16px; border-radius: 8px; background: rgb(0 0 0 / 0.72); font-size: 17px; font-weight: 600; pointer-events: none; }
  .controls { display: flex; align-items: center; gap: 8px; padding: 6px 10px; background: #1a1c20; color-scheme: dark; }
  .controls button { flex: none; width: 36px; height: 36px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 7px; background: none; }
  .controls button:hover:not(:disabled), select:hover:not(:disabled) { background: #33373e; }
  .controls button:disabled { opacity: 0.5; }
  .controls :focus-visible { outline-color: #fff; }
  .controls input { --from: #fff; --rest: #fff; --knob: #fff; }
  .controls span { font-size: 13px; }
  select { flex: none; min-height: 36px; padding: 0 4px; border: 0; background: none; font-size: 13px; }
  option { background: #1a1c20; color: #fff; }
  .seek { position: relative; flex: 1; min-width: 40px; display: grid; }
  .seek input { width: 100%; }
  .seek b { position: absolute; bottom: calc(100% + 4px); transform: translateX(-50%); padding: 2px 8px; border-radius: 5px; background: #000; font-size: 13px; pointer-events: none; }
  .volume { flex: none; width: 84px; }
  .gap { flex: 1; }
  @container (max-width: 560px) { .volume { display: none; } }
  @container (max-width: 430px) {
    .controls { gap: 2px; padding: 4px 6px; }
    .controls button { width: 33px; }
    .seek { margin: 0 4px; }
  }
  @container (max-width: 345px) { .controls button { width: 28px; } }
  .full { height: 100%; border-radius: 0; background: #000; }
  .full .screen { grid-row: 1 / -1; grid-column: 1; }
  .full .controls { grid-row: 2; grid-column: 1; z-index: 1; flex-wrap: wrap; padding: 44px 24px 16px; background: linear-gradient(transparent, rgb(0 0 0 / 0.82)); transition: opacity 200ms ease-out; }
  .full .controls button { width: 44px; height: 44px; }
  .full .controls span, .full select { font-size: 15px; }
  /* The slider gets a row of its own. */
  .full .seek { order: -1; flex: 1 0 100%; }
  .full .total { margin-right: auto; }
  .full .total::before { content: "/ "; }
  .full .controls button:hover:not(:disabled), .full select:hover { background: rgb(255 255 255 / 0.18); }
  .hidden .controls { opacity: 0; pointer-events: none; }
</style>
