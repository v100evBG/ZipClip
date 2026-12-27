<script lang="ts">
  import { Shrink, Star, Trash2 } from "@lucide/svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { app } from "./lib/app.svelte";
  import { binWithToast } from "./lib/bin";
  import { openBatch } from "./lib/batch.svelte";
  import * as f from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Disk } from "./lib/types";
  import Media from "./Media.svelte";
  import Thumb from "./Thumb.svelte";
  import Virtual from "./Virtual.svelte";

  let picked = $state<Record<number, boolean>>({}), current = $state<number | null>(null), busy = $state(false);
  let items = $derived([...app.items].sort((a, b) => b.size - a.size));
  let chosen = $derived(items.filter((i) => picked[i.id] && !i.favorite));
  let total = $derived(chosen.reduce((s, i) => s + i.size, 0));
  let rows = $derived(items.map((item) => ({ key: item.id, height: 70, item })));
  let used = $derived(items.reduce((s, i) => s + i.size, 0));
  let disk = $state<Disk | null>(null);
  $effect(() => {
    void items.length;
    invoke<Disk[]>("disk_space").then((d) => (disk = d[0] ?? null)).catch(() => {});
  });
  let shown = $derived(items.find((i) => i.id === current) ?? items[0]);

  const open = (id: number) => (app.viewer = { ids: items.map((i) => i.id), id });
  async function remove() {
    const ids = chosen.map((i) => i.id);
    busy = true; // also closes the preview, so Windows can move the file
    await binWithToast(ids);
    picked = {};
    busy = false;
  }
</script>

{#if items.length}
  <div class="space">
    <header><h1>{t("space")}</h1><p class="dim">{t("spaceIntro")}</p>
      <p class="sum num">{t("spaceUsed", { n: items.length, size: f.size(used) })}{#if disk}<span>{t("spaceFree", { size: f.size(disk.free), drive: disk.drive })}</span>{/if}</p></header>
    <div class="list"><Virtual {rows} tag="ul">
      {#snippet row({ item })}
        <li class={{ on: picked[item.id] && !item.favorite, current: shown?.id === item.id }}>
          {#if item.favorite}<span class="lock" title={t("protectedFile")}><Star size={17} fill="currentColor" /></span>
          {:else}<label class="tick"><input type="checkbox" bind:checked={picked[item.id]} aria-label="{f.label(item)}, {f.day(item)} {item.time_label}" /></label>{/if}
          <button title={t("openHint")} onclick={() => (current = item.id)} ondblclick={() => open(item.id)} onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); open(item.id); } }}>
            <span class="pic"><Thumb {item} /></span>
            <span class="text"><strong>{f.label(item)}</strong><span class="dim num">{f.day(item)} {item.time_label}{f.isClip(item) ? `, ${t("clip")}` : ""}{item.favorite ? `, ${t("protectedFile")}` : ""}</span></span>
            <b class="num">{f.size(item.size)}</b>
          </button>
        </li>
      {/snippet}
    </Virtual></div>
    <div class="preview">
      {#if shown && !busy && !app.viewer}
        <div class="media">{#key shown.id}<Media item={shown} mini />{/key}</div>
        <h2>{f.label(shown)}</h2>
        <p class="dim num">{shown.date_label} {shown.time_label}</p>
        <p class="dim num">{[f.game(shown), f.resolution(shown)].filter(Boolean).join(", ")}</p>
      {/if}
    </div>
    <footer>
      <div><b class="num">{chosen.length ? t("selected", { n: chosen.length, size: f.size(total) }) : t("nothingSelected")}</b><p class="dim">{t("binNote")}</p></div>
      {#if chosen.length}<button class="btn plain" onclick={() => (picked = {})}>{t("selectNone")}</button>{/if}
      <button class="btn big" title={t("shrinkIntro")} onclick={() => openBatch(chosen.filter((i) => i.kind === "video").map((i) => i.id))}><Shrink size={18} />{t(chosen.length ? "shrink" : "shrinkOld")}</button>
      <button class="btn danger big" disabled={!chosen.length || busy} onclick={remove}><Trash2 size={18} />{t("toBin")}</button>
    </footer>
  </div>
{:else if app.loaded}
  <div class="empty"><h1>{t("emptyTitle")}</h1><p class="dim">{t("emptyText")}</p></div>
{/if}

<style>
  .space { height: 100%; display: grid; grid-template: auto minmax(0, 1fr) auto / minmax(0, 1fr) minmax(280px, 38%); }
  header { grid-column: 1 / -1; padding: 16px 20px 12px; }
  .sum { display: flex; gap: 22px; font-weight: 600; padding-top: 8px; }
  .list { min-height: 0; padding-left: 12px; }
  li { display: flex; align-items: center; height: 70px; padding-right: 12px; border-radius: 8px; }
  li:hover { background: var(--side); }
  li.current { background: var(--hover); }
  li.on { background: var(--accent-soft); }
  /* The whole space around the box can be clicked. */
  .tick, .lock { flex: none; width: 46px; height: 100%; display: grid; place-items: center; }
  .tick input { width: 22px; height: 22px; margin: 0; }
  .lock { display: grid; place-items: center; }
  li button { flex: 1; min-width: 0; display: grid; grid-template-columns: 96px minmax(0, 1fr) auto; gap: 13px; align-items: center; padding: 8px 0; border: 0; background: none; text-align: left; }
  .text { display: grid; }
  .text strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  li.on .dim { color: inherit; }
  .preview { padding: 2px 20px 12px 12px; min-height: 0; overflow: hidden; }
  .media { aspect-ratio: 16 / 11; margin-bottom: 12px; }
  h2 { overflow-wrap: anywhere; }
  footer { grid-column: 1 / -1; display: flex; align-items: center; gap: 10px; padding: 12px 20px; border-top: 1px solid var(--line); }
  footer div { margin-right: auto; }
</style>
