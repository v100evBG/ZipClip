<script lang="ts">
  import { SlidersHorizontal, Star } from "@lucide/svelte";
  import { app, setFavorite } from "./lib/app.svelte";
  import * as f from "./lib/format";
  import { t, type Key } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import Thumb from "./Thumb.svelte";

  const none = { size: "", length: "", resolution: "", codec: "" };
  let game = $state(""), kind = $state(""), sort = $state("newest"), group = $state("gDay");
  let favorites = $state(false), more = $state(false), extra = $state({ ...none });

  const sorts: Record<string, (a: Item, b: Item) => number> = {
    newest: (a, b) => b.taken - a.taken, oldest: (a, b) => a.taken - b.taken,
    largest: (a, b) => b.size - a.size, smallest: (a, b) => a.size - b.size,
    longest: (a, b) => b.duration - a.duration, shortest: (a, b) => a.duration - b.duration,
    byName: (a, b) => a.name.localeCompare(b.name, app.settings.lang, { numeric: true }),
  };
  const groups: Record<string, (i: Item) => string> = {
    gDay: f.day, gMonth: f.month, gGame: f.game,
    gSize: (i) => t(f.sizeKey(i)), gLength: (i) => (i.kind === "image" ? t("images") : t(f.lengthKey(i))),
    gResolution: f.resolution, gCodec: f.codec, gNone: () => "",
  };
  const uniq = (list: string[]) => [...new Set(list.filter(Boolean))].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));

  let games = $derived(uniq(app.items.map(f.game)));
  let resolutions = $derived(uniq(app.items.map(f.resolution)));
  let codecs = $derived(uniq(app.items.map(f.codec)));
  let filtering = $derived(!!(game || kind || favorites || Object.values(extra).some(Boolean)));

  let shown = $derived(
    app.items
      .filter((i) =>
        (!game || f.game(i) === game) && (!kind || i.kind === kind) && (!favorites || i.favorite) &&
        (!extra.size || f.sizeKey(i) === extra.size) &&
        (!extra.length || (i.kind === "video" && f.lengthKey(i) === extra.length)) &&
        (!extra.resolution || f.resolution(i) === extra.resolution) && (!extra.codec || f.codec(i) === extra.codec))
      .sort(sorts[sort]),
  );
  let sections = $derived.by(() => {
    const map = new Map<string, Item[]>();
    for (const i of shown) {
      const k = groups[group](i);
      const list = map.get(k);
      if (list) list.push(i);
      else map.set(k, [i]);
    }
    return [...map];
  });
  let order = $derived(sections.flatMap(([, list]) => list.map((i) => i.id)));

  function clear() {
    game = kind = "";
    favorites = false;
    extra = { ...none };
  }
</script>

{#snippet options(keys: string[])}
  {#each keys as k (k)}<option value={k}>{t(k as Key)}</option>{/each}
{/snippet}
{#snippet names(list: string[])}
  {#each list as n (n)}<option value={n}>{n}</option>{/each}
{/snippet}

<div class="lib">
  <header>
    <select class={{ on: game }} bind:value={game} aria-label={t("game")}><option value="">{t("allGames")}</option>{@render names(games)}</select>
    <select class={{ on: kind }} bind:value={kind} aria-label={t("showOnly")}>
      <option value="">{t("everything")}</option><option value="video">{t("videos")}</option><option value="image">{t("images")}</option>
    </select>
    <button class={["btn", { on: favorites }]} aria-pressed={favorites} onclick={() => (favorites = !favorites)}><Star size={16} fill={favorites ? "currentColor" : "none"} />{t("favorites")}</button>
    <select bind:value={sort} aria-label={t("sortBy")}>{@render options(Object.keys(sorts))}</select>
    <select bind:value={group} aria-label={t("groupBy")}>{@render options(Object.keys(groups))}</select>
    <button class={["btn", { on: more }]} aria-expanded={more} onclick={() => (more = !more)}><SlidersHorizontal size={16} />{t("moreFilters")}</button>
    {#if more}
      <div class="more">
        <label>{t("size")}<select class={{ on: extra.size }} bind:value={extra.size}><option value="">{t("any")}</option>{@render options(["s0", "s1", "s2", "s3"])}</select></label>
        <label>{t("length")}<select class={{ on: extra.length }} bind:value={extra.length}><option value="">{t("any")}</option>{@render options(["l0", "l1", "l2", "l3"])}</select></label>
        <label>{t("resolution")}<select class={{ on: extra.resolution }} bind:value={extra.resolution}><option value="">{t("any")}</option>{@render names(resolutions)}</select></label>
        <label>{t("codec")}<select class={{ on: extra.codec }} bind:value={extra.codec}><option value="">{t("any")}</option>{@render names(codecs)}</select></label>
      </div>
    {/if}
  </header>

  <div class="scroll">
    {#each sections as [title, list] (title)}
      <section style:contain-intrinsic-size="auto {Math.ceil(list.length / 4) * 210 + 50}px">
        {#if title}<h2>{title}</h2>{/if}
        <div class="grid">
          {#each list as item (item.id)}
            <div class="card">
              <button class="open" onclick={() => (app.viewer = { ids: order, id: item.id })} aria-label="{f.label(item)}, {f.day(item)} {item.time_label}">
                <Thumb {item} />
                <strong>{f.label(item)}</strong>
                <span class="dim num">{group === "gDay" ? item.time_label : f.day(item)}, {f.size(item.size)}</span>
              </button>
              <button class={["star", { fav: item.favorite }]} title={t(item.favorite ? "removeFavorite" : "addFavorite")} aria-label={t(item.favorite ? "removeFavorite" : "addFavorite")} onclick={() => setFavorite(item, !item.favorite)}>
                <Star size={17} fill={item.favorite ? "currentColor" : "none"} />
              </button>
            </div>
          {/each}
        </div>
      </section>
    {:else}
      {#if app.loaded}
        <div class="empty">
          {#if filtering}
            <h1>{t("noMatch")}</h1><button class="btn" onclick={clear}>{t("clearFilters")}</button>
          {:else}
            <h1>{t("emptyTitle")}</h1><p class="dim">{t("emptyText")}</p>
          {/if}
        </div>
      {/if}
    {/each}
  </div>
</div>

<style>
  .lib { height: 100%; display: flex; flex-direction: column; }
  header { display: flex; flex-wrap: wrap; gap: 8px; padding: 14px 20px 12px; border-bottom: 1px solid var(--line); }
  select.on { background: var(--accent-soft); border-color: var(--accent-line); }
  .more { flex-basis: 100%; display: flex; flex-wrap: wrap; gap: 14px; padding-top: 4px; }
  .more label { display: grid; gap: 4px; font-size: 13px; }
  .scroll { flex: 1; overflow-y: auto; padding: 4px 20px 24px; }
  section { content-visibility: auto; padding-top: 18px; }
  h2 { margin-bottom: 10px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(205px, 1fr)); gap: 18px 14px; }
  .card { position: relative; min-width: 0; }
  .open { display: grid; width: 100%; padding: 0; border: 0; background: none; text-align: left; border-radius: 7px; }
  .open strong { font-weight: 600; margin-top: 7px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .open :global(img) { transition: transform 220ms cubic-bezier(0.16, 1, 0.3, 1); }
  .open:hover :global(img) { transform: scale(1.035); }
  .star { position: absolute; top: 6px; right: 6px; width: 32px; height: 32px; display: grid; place-items: center; border: 0; border-radius: 7px; background: rgb(0 0 0 / 0.62); color: #fff; opacity: 0; transition: opacity 150ms ease-out; }
  .card:hover .star, .star:focus-visible, .star.fav { opacity: 1; }
</style>
