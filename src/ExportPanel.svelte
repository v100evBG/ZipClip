<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { CircleAlert, CircleCheck, Download, Link, Replace } from "@lucide/svelte";
  import { size } from "./lib/format";
  import { exportError, t } from "./lib/i18n";
  import { job, runJob } from "./lib/job.svelte";
  import JobStatus from "./JobStatus.svelte";
  import type { Item, Options, Summary } from "./lib/types";

  let { item, start, end, volume = $bindable(1), onreplace }:
    { item: Item; start: number; end: number; volume: number; onreplace: (options: Options, suffix: string) => void } = $props();

  type Choice = "original" | "discord" | "small" | "own";
  const LIMITS = { discord: 20, small: 10 };
  let choice = $state<Choice>("original"), own = $state(50);
  let adv = $state<Pick<Options, "codec" | "height" | "fps" | "quality" | "audio">>({ codec: "auto", height: 0, fps: 0, quality: "high", audio: "auto" });
  let exact = $state(false);
  let summary = $state<Summary | null>(null), problem = $state("");

  let target = $derived(choice === "original" ? null : choice === "own" ? Math.max(1, own || 1) : LIMITS[choice]);
  let trimmed = $derived(start > 0.05 || item.duration - end > 0.05);
  let options = $derived<Options>({ start, end, target_mb: target, exact: exact && trimmed, volume, ...adv });
  let suffix = $derived(target ? `(${target} MB)` : t(trimmed ? "sTrimmed" : "sCopy"));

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
  <fieldset>
    <legend>{t("howBig")}</legend>
    {@render option("original", t("origQuality"), choice === "original" && summary ? t("about", { size: size(summary.bytes) }) : "")}
    {@render option("discord", t("discordFree"), t("under", { n: LIMITS.discord }))}
    {@render option("small", t("extraSmall"), t("under", { n: LIMITS.small }))}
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

  {#if item.audio_tracks}
    <label class="sound">{t("soundLevel", { n: Math.round(volume * 100) })}<input type="range" min="0" max="3" step="0.1" bind:value={volume} /></label>
    {#if item.audio_tracks > 1}<p class="dim">{t("micNote")}</p>{/if}
  {/if}

  <details>
    <summary>{t("advanced")}</summary>
    <div class="adv">
      <label>{t("codec")}<select bind:value={adv.codec}><option value="auto">{t("auto")}</option><option value="h264">H.264</option><option value="hevc">HEVC</option><option value="av1">AV1</option></select></label>
      <label>{t("resolution")}<select bind:value={adv.height}><option value={0}>{t("auto")}</option>{#each heights.filter((h) => h < item.height) as h (h)}<option value={h}>{h}p</option>{/each}</select></label>
      <label>{t("frameRate")}<select bind:value={adv.fps}><option value={0}>{t("auto")}</option>{#each rates.filter((r) => r < Math.round(item.fps)) as r (r)}<option value={r}>{r} fps</option>{/each}</select></label>
      {#if !target}<label>{t("quality")}<select bind:value={adv.quality}><option value="high">{t("qHigh")}</option><option value="normal">{t("qNormal")}</option><option value="low">{t("qLow")}</option></select></label>{/if}
      {#if item.audio_tracks}
        <label>{t("audio")}<select bind:value={adv.audio}><option value="auto">{t("auto")}</option>
          {#if item.audio_tracks > 1}<option value="mix">{t("aMix")}</option><option value="separate">{t("aSeparate")}</option><option value="game">{t("aGame")}</option><option value="mic">{t("aMic")}</option>{/if}
          <option value="none">{t("aNone")}</option></select></label>
      {/if}
    </div>
  </details>

  <div class="actions">
    <JobStatus {item} />
    {#if !job.running}
      <button class="btn primary big" disabled={!!problem} onclick={() => runJob(item.id, "export_clip", { options, suffix, replace: false })}><Download size={18} />{t("saveCopy")}</button>
      <button class="btn big" disabled={!!problem} onclick={() => runJob(item.id, "share_item", { options }, summary?.untouched ? "upload" : "convert")}><Link size={18} />{t("getLink")}</button>
      <p class="dim small">{t("linkNote")}</p>
      {#if !item.favorite && !summary?.untouched}<button class="btn plain" disabled={!!problem} onclick={() => onreplace(options, suffix)}><Replace size={16} />{t("saveReplace")}</button>{/if}
    {/if}
  </div>
</section>

<style>
  section { display: flex; flex-direction: column; gap: 12px; }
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
  .actions { display: grid; gap: 8px; }
  .small { font-size: 13px; }
</style>
