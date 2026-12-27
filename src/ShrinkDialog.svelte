<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { CircleAlert, CircleCheck, X } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { batch, runBatch, share, stopBatch } from "./lib/batch.svelte";
  import { isClip, size } from "./lib/format";
  import { t } from "./lib/i18n";
  import { job } from "./lib/job.svelte";
  import { DISCORD } from "./lib/types";

  let box: HTMLDialogElement;
  let codec = $state("hevc"), quality = $state("normal"), height = $state(0), months = $state(3), sure = $state(false);
  /** Average megabits per second of the videos here, after shrinking, for each quality. */
  let speeds = $state.raw<Record<string, number>>({});
  let expected = $state.raw(new Map<number, number>());
  $effect(() => {
    if (batch.open) batch.unseen = false;
    if (batch.open && !box.open) {
      sure = false;
      box.showModal();
    }
    if (!batch.open && box.open) box.close();
  });

  let pool = $derived.by(() => {
    if (!batch.open || batch.stage !== "ask") return [];
    const videos = app.items.filter((i) => i.kind === "video" && i.status === 1 && i.duration > 0);
    if (batch.picked.length) {
      const picked = new Set(batch.picked);
      return videos.filter((i) => picked.has(i.id));
    }
    const before = Date.now() / 1000 - months * 30 * 86_400;
    return videos.filter((i) => !isClip(i) && i.taken < before);
  });
  let tallest = $derived(pool.reduce((max, i) => Math.max(max, i.height), 0));
  let heights = $derived([2160, 1440, 1080, 720, 480].filter((h) => h < tallest));
  /** 0 keeps the size, also when the chosen one is not on offer for these videos. */
  let target = $derived(heights.includes(height) ? height : 0);
  $effect(() => {
    const videos = pool, ids = videos.map((i) => i.id), wanted = { codec, height: target }, chosen = quality;
    speeds = {};
    if (!ids.length || batch.goal !== "shrink") return;
    let current = true;
    const plan = (q: string) => invoke<[number, number][]>("plan_shrink", { ids, ...wanted, quality: q });
    Promise.all(["normal", "low"].map(plan)).then((plans) => {
      if (!current) return;
      expected = new Map(plans[chosen === "low" ? 1 : 0]);
      speeds = Object.fromEntries(["normal", "low"].map((q, n) => {
        const sizes = new Map(plans[n]), known = videos.filter((i) => sizes.has(i.id));
        const seconds = known.reduce((s, i) => s + i.duration, 0);
        return [q, seconds ? (known.reduce((s, i) => s + sizes.get(i.id)!, 0) * 8) / seconds / 1e6 : 0];
      }));
    }).catch(() => {});
    return () => { current = false; };
  });
  /** What to expect at 60 fps when there are no videos to measure, from the same figures the app plans with. */
  function typical(q: string) {
    const h = target || 1080;
    return ((codec === "av1" ? 0.034 : 0.04) * h * h * (16 / 9) * 30 * 2 ** 0.6 * (q === "low" ? 0.8 : 1.5)) / 1e6;
  }
  const rate = (q: string) => (speeds[q] || typical(q)).toLocaleString(app.region, { maximumFractionDigits: 1 });
  let free = $derived(pool.filter((i) => !i.favorite));
  const win = (i: { id: number; size: number }) => i.size - (expected.get(i.id) ?? i.size);
  /** Only the ones that get clearly smaller, with the biggest win first in case it is stopped early. */
  let worth = $derived(free.filter((i) => win(i) > i.size * 0.15).sort((a, b) => win(b) - win(a)));
  let list = $derived(batch.goal === "copies" ? pool : worth);
  let limit = $derived(DISCORD[app.settings.discord]);
  let title = $derived(
    batch.stage === "running" ? t(batch.goal === "copies" ? "makingClips" : "shrinking", { n: Math.min(batch.at + 1, batch.queue.length), total: batch.queue.length })
    : t(batch.stage === "done" ? (batch.stopping ? "stopped" : "batchReady") : batch.picked.length ? "shrinkPicked" : "shrinkOld"),
  );
  function go() {
    runBatch(list.map((i) => i.id), batch.goal === "copies" ? { goal: "copies", target: limit } : { goal: "shrink", codec, quality, height: target });
  }
</script>

<!-- Closing while it works only hides it: the progress stays in the sidebar. -->
<dialog bind:this={box} onclose={() => (batch.open = false)} aria-labelledby="shrink-title">
  <header>
    {#if batch.stage === "done"}<span class={batch.failed.length ? "bad" : "ok"}>{#if batch.failed.length}<CircleAlert size={21} />{:else}<CircleCheck size={21} />{/if}</span>{/if}
    <h2 id="shrink-title">{title}</h2>
    <button class="btn plain icon" aria-label={t("close")} onclick={() => (batch.open = false)}><X size={17} /></button>
  </header>

  {#if batch.stage === "ask"}
    {#if batch.picked.length}
      <div class="two">
        <button class={["btn", { on: batch.goal === "shrink" }]} aria-pressed={batch.goal === "shrink"} onclick={() => (batch.goal = "shrink")}>{t("goalShrink")}</button>
        <button class={["btn", { on: batch.goal === "copies" }]} aria-pressed={batch.goal === "copies"} onclick={() => (batch.goal = "copies")}>{t("goalCopies", { n: limit })}</button>
      </div>
    {:else}
      <label>{t("olderThan")}<select bind:value={months}><option value={0}>{t("anyAge")}</option><option value={1}>{t("age1")}</option><option value={3}>{t("age3")}</option><option value={6}>{t("age6")}</option><option value={12}>{t("age12")}</option></select></label>
    {/if}
    {#if batch.goal === "shrink"}
      <div class="two">
        <label>{t("codec")}<select bind:value={codec}><option value="hevc">HEVC</option><option value="av1">AV1</option></select></label>
        <label>{t("quality")}<select bind:value={quality}><option value="normal">{t("qAbout", { q: t("qNormal"), n: rate("normal") })}</option><option value="low">{t("qAbout", { q: t("qLowShort"), n: rate("low") })}</option></select></label>
      </div>
      <label>{t("resolution")}<select bind:value={() => target, (v) => (height = v)}><option value={0}>{t("keepSize")}</option>{#each heights as h (h)}<option value={h}>{h}p</option>{/each}</select></label>
      <p class="dim">{t("mbpsNote")} {t(codec === "av1" ? "av1Slow" : "hevcNote")}</p>
      <div class="warn"><CircleAlert size={18} /><div><b>{t("shrinkWarnTitle")}</b><p>{t("shrinkWarn")}</p></div></div>
    {:else}<p class="dim">{t("copiesNote")}</p>{/if}
    {#if list.length}
      <p class="num"><b>{t("shrinkCount", { n: list.length, size: size(list.reduce((s, i) => s + i.size, 0)) })}</b>
        {#if batch.goal === "shrink"}<br />{t("shrinkSaves", { size: size(list.reduce((s, i) => s + win(i), 0)) })}{/if}</p>
    {:else}<p><b>{t("shrinkNone")}</b></p>{/if}
    {#if batch.goal === "shrink"}
      {#if pool.length > free.length}<p class="dim">{t("shrinkFavorites", { n: pool.length - free.length })}</p>{/if}
      {#if free.length > worth.length}<p class="dim">{t("shrinkSmall", { n: free.length - worth.length })}</p>{/if}
      <label class="check"><input type="checkbox" bind:checked={sure} />{t("shrinkSure")}</label>
    {/if}
    <div class="two end">
      <button class="btn big" onclick={() => (batch.open = false)}>{t("cancel")}</button>
      <button class="btn primary big" disabled={!list.length || job.running || (batch.goal === "shrink" && !sure)} onclick={go}>{t(batch.goal === "copies" ? "makeCopies" : "shrink")}</button>
    </div>
  {:else if batch.stage === "running"}
    <div class="progress"><progress max="1" value={share()} aria-label={title}></progress><b class="num">{Math.round(share() * 100)}%</b></div>
    {#if batch.saved}<p class="num">{t("savedSoFar", { size: size(batch.saved) })}</p>{/if}
    <p class="dim">{t("stopNote")}</p>
    <div class="two end">
      <button class="btn big" disabled={batch.stopping} onclick={stopBatch}>{t("stop")}</button>
      <button class="btn big" onclick={() => (batch.open = false)}>{t("hide")}</button>
    </div>
  {:else}
    <p class="num">{t("batchDone", { n: batch.finished })}{#if batch.saved}<br /><b>{t("savedSoFar", { size: size(batch.saved) })}</b>{/if}</p>
    {#if batch.goal === "shrink" && batch.finished}<p class="dim">{t("binNote")}</p>{/if}
    {#if batch.skipped}<p class="dim">{t("shrinkSmall", { n: batch.skipped })}</p>{/if}
    {#if batch.failed.length}<ul class="bad">{#each batch.failed as line, i (i)}<li>{line}</li>{/each}</ul>{/if}
    <div class="two end">
      {#if batch.goal === "shrink" && batch.finished}<button class="btn big" onclick={() => invoke("open_recycle_bin")}>{t("openBin")}</button>{:else}<span></span>{/if}
      <button class="btn primary big" onclick={() => (batch.open = false)}>{t("done")}</button>
    </div>
  {/if}
</dialog>

<style>
  dialog { width: min(480px, calc(100vw - 40px)); padding: 16px 18px 18px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg); color: var(--ink); box-shadow: 0 16px 48px rgb(0 0 0 / 0.36); }
  dialog[open] { display: grid; gap: 12px; animation: pop 180ms cubic-bezier(0.16, 1, 0.3, 1); }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  @keyframes pop { from { opacity: 0; transform: translateY(8px); } }
  header { display: flex; align-items: center; gap: 9px; }
  header span { display: grid; }
  h2 { font-size: 17px; margin-right: auto; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .two .btn { white-space: normal; padding: 6px 10px; }
  .end { margin-top: 4px; }
  label { display: grid; gap: 4px; font-size: 13px; }
  .check { display: flex; align-items: center; gap: 10px; font-size: inherit; }
  .check input { width: 18px; height: 18px; margin: 0; flex: none; }
  .warn { display: flex; gap: 9px; padding: 10px 12px; border-radius: 8px; background: var(--bad-soft); }
  .warn :global(svg) { color: var(--bad); margin-top: 1px; }
  .progress { display: flex; align-items: center; gap: 12px; }
  .progress b { min-width: 40px; text-align: right; }
  .ok { color: var(--ok); }
  .bad { color: var(--bad); }
  ul { margin: 0; padding-left: 18px; max-height: 160px; overflow-y: auto; }
</style>
