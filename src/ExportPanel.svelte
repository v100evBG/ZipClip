<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { CircleAlert, CircleCheck, ClipboardCopy, Download, Link, Replace } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { label, size, trackKinds } from "./lib/format";
  import { exportError, t } from "./lib/i18n";
  import { ask, begin } from "./lib/job.svelte";
  import { bake, type Mark } from "./lib/marks";
  import SendBox from "./SendBox.svelte";
  import { DISCORD, type Item, type Options, type Summary } from "./lib/types";

  let { item, start, end, volume = $bindable(1), mic = $bindable(1), chat = $bindable(1), marks, shortName }:
    { item: Item; start: number; end: number; volume: number; mic: number; chat: number; marks: Mark[]; shortName: (tag: string) => string } = $props();

  type Choice = "original" | "discord" | "small" | "own";
  let limits = $derived({ discord: DISCORD[app.settings.discord], small: 10 });
  let choice = $state<Choice>("original"), own = $state(50);
  let adv = $state<Pick<Options, "codec" | "height" | "fps" | "quality" | "audio">>({ codec: "auto", height: 0, fps: 0, quality: "high", audio: untrack(() => item.audio_tracks) > 1 ? "mix" : "auto" });
  let exact = $state(false);
  let summary = $state<Summary | null>(null), problem = $state("");

  let target = $derived(choice === "original" ? null : choice === "own" ? Math.max(1, own || 1) : limits[choice]);
  let trimmed = $derived(start > 0.05 || item.duration - end > 0.05);
  let options = $derived<Options>({ start, end, target_mb: target, exact: exact && trimmed, volume, mic, chat, ...adv, marks: bake(marks, item, false) });
  let kinds = $derived(trackKinds(item));
  let tag = $derived(target ? `${target} MB` : t(trimmed ? "sTrimmed" : "sCopy"));
  const GIF_SECONDS = 30;
  let width = $state(480);
  const other = (format: "gif" | "mp3" | "ogg") => ask("save", { ...request(), summary: null, format, width }, label(item));
  /** Without this, saving would only make a second copy of the same file. */
  let changed = $derived(target !== null || (!!summary && !summary.untouched));
  const request = () => ({ item, options: { ...$state.snapshot(options), marks: bake(marks, item, true) }, trimmed, summary });

  /** Straight to the clipboard, under the name a saved copy would get. */
  function clipboard() {
    if (ask("save", request(), shortName(tag))) begin(true);
  }

  const heights = [2160, 1440, 1080, 720, 480];
  const rates = [120, 60, 30];

  $effect(() => {
    const wanted = $state.snapshot(options);
    let current = true;
    const timer = setTimeout(async () => {
      try {
        const s = await invoke<Summary>("plan_export", { id: item.id, options: wanted });
        if (current) [summary, problem] = [s, ""];
      } catch (e) {
        if (current) [summary, problem] = [null, exportError(e)];
      }
    }, 90);
    return () => { current = false; clearTimeout(timer); };
  });
  const words = { lossless: "qLossless", good: "qGood", soft: "qSoft", poor: "qPoor" } as const;
</script>

{#snippet option(value: Choice, title: string, note: string)}
  <label class="opt"><input type="radio" bind:group={choice} {value} /><span>{title}{#if note}<small>{note}</small>{/if}</span></label>
{/snippet}

<section>
  <div class="choices">
  <SendBox path={item.path} title={t("dragMe")} note={t(item.size <= limits.discord * 1_000_000 ? "fitsDiscord" : "tooBigDiscord", { size: size(item.size) })} thumb={item.thumb} />
  <fieldset>
    <legend>{t("howBig")}</legend>
    {@render option("original", t("origQuality"), choice === "original" && summary ? t("about", { size: size(summary.bytes) }) : "")}
    {@render option("discord", t(({ free: "discordFree", basic: "discordBasic", nitro: "discordNitro" } as const)[app.settings.discord]), t("under", { n: limits.discord }))}
    {@render option("small", t("extraSmall"), t("under", { n: limits.small }))}
    {@render option("own", t("ownSize"), "")}
    {#if choice === "own"}<label class="own"><input type="number" min="1" max="100000" bind:value={own} aria-label={t("ownSize")} />MB</label>{/if}
  </fieldset>

  {#if choice === "original" && trimmed}
    <div class="cuts">
      <button class={["btn", { on: !exact }]} aria-pressed={!exact} onclick={() => (exact = false)}>{t("quickCut")}</button>
      <button class={["btn", { on: exact }]} aria-pressed={exact} onclick={() => (exact = true)}>{t("exactCut")}</button>
      <p class="dim">{t(exact ? "exactNote" : "quickNote")}</p>
    </div>
  {/if}

  {#if problem}<p class="say bad"><CircleAlert size={17} />{problem}</p>
  {:else if summary}
    <p class={["say", { bad: summary.quality === "poor" }]}>
      {#if summary.quality === "poor"}<CircleAlert size={17} />{:else}<CircleCheck size={17} />{/if}
      {t(words[summary.quality], { h: summary.height, fps: summary.fps })}
    </p>
  {/if}

  {#if marks.length && !problem}<p class="dim small">{t(item.hdr ? "drawnHdr" : "drawnNote")}</p>{/if}

  {#if item.audio_tracks}
    <label class="sound">{t(item.audio_tracks > 1 ? "gameLevel" : "soundLevel", { n: Math.round(volume * 100) })}<input type="range" min="0" max="3" step="0.1" bind:value={volume} style:--at="{volume / 3 * 100}%" /></label>
    {#if item.audio_tracks > 1}
      {#if kinds.includes("chat")}<label class="sound">{t("chatLevel", { n: Math.round(chat * 100) })}<input type="range" min="0" max="3" step="0.1" bind:value={chat} style:--at="{chat / 3 * 100}%" /></label>{/if}
      {#if kinds.includes("mic")}<label class="sound">{t("micLevel", { n: Math.round(mic * 100) })}<input type="range" min="0" max="3" step="0.1" bind:value={mic} style:--at="{mic / 3 * 100}%" /></label>{/if}
      <p class="dim">{t(item.audio_tracks > 2 ? "tracksNote" : "micNote")}</p>{/if}
  {/if}

  <details>
    <summary>{t("advanced")}</summary>
    <div class="adv">
      <label>{t("codec")}<select bind:value={adv.codec}><option value="auto">{t("auto")}</option><option value="h264">H.264</option><option value="hevc">HEVC</option><option value="av1">AV1</option></select></label>
      <label>{t("resolution")}<select bind:value={adv.height}><option value={0}>{t("auto")}</option>{#each heights.filter((h) => h < item.height) as h (h)}<option value={h}>{h}p</option>{/each}</select></label>
      <label>{t("frameRate")}<select bind:value={adv.fps}><option value={0}>{t("auto")}</option>{#each rates.filter((r) => r < Math.round(item.fps)) as r (r)}<option value={r}>{r} fps</option>{/each}</select></label>
      {#if !target}<label>{t("quality")}<select bind:value={adv.quality}><option value="high">{t("qHigh")}</option><option value="normal">{t("qNormal")}</option><option value="low">{t("qLow")}</option></select></label>{/if}
      {#if item.audio_tracks}
        <label>{t("audio")}<select bind:value={adv.audio}>
          {#if item.audio_tracks < 2}<option value="auto">{t("auto")}</option>{/if}
          {#if item.audio_tracks > 1}<option value="mix">{t(item.audio_tracks > 2 ? "aMixAll" : "aMix")}</option><option value="separate">{t("aSeparate")}</option><option value="game">{t("aGame")}</option>{#if kinds.includes("mic")}<option value="mic">{t("aMic")}</option>{/if}{/if}
          <option value="none">{t("aNone")}</option></select></label>
      {/if}
    </div>
  </details>

  <div class="others">
    <b>{t("saveAs")}</b>
    <div class="line">
      <button class="btn" disabled={end - start > GIF_SECONDS + 0.05} onclick={() => other("gif")}>GIF</button>
      <select bind:value={width} aria-label={t("gifSize")} title={t("gifSize")}><option value={320}>320 px</option><option value={480}>480 px</option><option value={640}>640 px</option></select>
      {#if item.audio_tracks}<button class="btn" title={t("soundOnly")} onclick={() => other("mp3")}>MP3</button><button class="btn" title={t("soundOnly")} onclick={() => other("ogg")}>OGG</button>{/if}
    </div>
    <p class="dim">{t(end - start > GIF_SECONDS + 0.05 ? "gifTooLong" : "saveAsNote", { n: GIF_SECONDS })}</p>
  </div>

  </div>

  <div class="actions">
    <div class="two">
      <button class="btn primary big" disabled={!!problem || !changed} title={changed ? undefined : t("nothingChanged")} onclick={() => ask("save", request(), shortName(tag))}><Download size={18} />{t("saveCopy")}</button>
      <button class="btn big" disabled={!!problem} title={t("linkNote")} onclick={() => ask("link", request())}><Link size={18} />{t("getLink")}</button>
      <button class="btn big all" disabled={!!problem || !changed} title={t(changed ? "clipboardNote" : "nothingChanged")} onclick={clipboard}><ClipboardCopy size={18} />{t("toClipboard")}</button>
    </div>
    {#if !changed && !problem && summary}<p class="dim small hint">{t("nothingChanged")}</p>{/if}
    <p class="dim small">{t("linkNote")}</p>
    {#if !item.favorite && !summary?.untouched}<div class="apart"><button class="btn plain" disabled={!!problem} onclick={() => ask("replace", request())}><Replace size={16} />{t("saveReplace")}</button></div>{/if}
  </div>
</section>

<style>
  /* The buttons stay in place while the choices above them scroll. */
  section { height: 100%; display: flex; flex-direction: column; }
  .choices { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 12px; padding: 2px 8px 12px 2px; }
  .choices > :global(*) { flex: none; }
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: 6px; }
  legend { font-weight: 600; font-size: 15px; padding: 0 0 8px; }
  .opt { display: flex; gap: 10px; padding: 8px 11px; border: 1px solid var(--line); border-radius: 7px; transition: background 150ms ease-out; }
  .opt:hover { background: var(--side); }
  .opt:has(:checked) { background: var(--accent-soft); border-color: var(--accent-line); }
  .opt:has(:focus-visible) { outline: 2px solid var(--accent-line); outline-offset: 2px; }
  .opt input { margin: 3px 0 0; accent-color: var(--accent-line); outline: none; }
  .opt small { display: block; font-size: 13px; color: var(--dim); }
  .opt:has(:checked) small { color: inherit; }
  .own { display: flex; align-items: center; gap: 8px; }
  .own input { width: 110px; min-height: 36px; border: 1px solid var(--ctl-line); border-radius: 7px; background: var(--ctl); padding: 0 10px; }
  .cuts { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .cuts p { grid-column: 1 / -1; font-size: 13px; }
  .say { display: flex; gap: 8px; }
  .say :global(svg) { color: var(--ok); margin-top: 1px; }
  .say.bad :global(svg) { color: var(--bad); }
  .sound { display: grid; gap: 4px; }
  .adv { display: grid; gap: 9px; padding-top: 10px; }
  .adv label { display: grid; gap: 3px; font-size: 13px; }
  .others { display: grid; gap: 6px; padding-top: 4px; }
  .others .line { display: flex; flex-wrap: wrap; gap: 6px; }
  .others p { font-size: 13px; }
  .actions { display: grid; gap: 7px; padding: 12px 8px 0 2px; border-top: 1px solid var(--line); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .two .btn { padding: 0 6px; font-size: 14px; }
  .all { grid-column: 1 / -1; }
  .apart { border-top: 1px solid var(--line); padding-top: 5px; display: grid; }
  .small { font-size: 13px; }
  @media (max-height: 680px) { .hint { display: none; } }
</style>
