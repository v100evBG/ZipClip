<script lang="ts">
  import { Check, Dices, FolderOpen, Scissors, Search, Shrink, Sparkles, SlidersHorizontal, Star, Trash2, X } from "@lucide/svelte";
  import { app, setFavorite, setFavorites, surprise } from "./lib/app.svelte";
  import { batch, openBatch } from "./lib/batch.svelte";
  import { binWithToast } from "./lib/bin";
  import { invoke } from "@tauri-apps/api/core";
  import { job } from "./lib/job.svelte";
  import * as f from "./lib/format";
  import { t, type Key } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import { textOn } from "./lib/theme";
  import NameEdit from "./NameEdit.svelte";
  import Skim from "./Skim.svelte";
  import TagMenu from "./TagMenu.svelte";
  import Thumb from "./Thumb.svelte";
  import Virtual from "./Virtual.svelte";

  const none = { size: "", length: "", resolution: "", codec: "" };
  const GAP = 14, SIDE = 20;
  let search = $state(""), from = $state(""), searchBox = $state<HTMLInputElement>(), width = $state(0);
  let tag = $state(0), game = $state(""), kind = $state(""), sort = $state("newest"), group = $state("gDay");
  let favorites = $state(false), more = $state(false), extra = $state({ ...none });

  const sorts: Record<string, (a: Item, b: Item) => number> = {
    newest: (a, b) => b.taken - a.taken, oldest: (a, b) => a.taken - b.taken,
    largest: (a, b) => b.size - a.size, smallest: (a, b) => a.size - b.size,
    longest: (a, b) => b.duration - a.duration, shortest: (a, b) => a.duration - b.duration,
    byName: (a, b) => f.label(a).localeCompare(f.label(b), app.settings.lang, { numeric: true }),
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
  let filtering = $derived(!!(search.trim() || from || game || tag || kind || favorites || Object.values(extra).some(Boolean)));

  /** Every word has to appear in the name, game or date, in any order. */
  let words = $derived(search.toLowerCase().split(/\s+/).filter(Boolean));
  const named = (i: Item) => app.tags.filter((g) => i.tags.includes(g.id));
  // A deleted tag can't stay chosen.
  $effect(() => { if (tag && !app.tags.some((g) => g.id === tag)) tag = 0; });
  const matches = (i: Item) => {
    const text = `${i.name} ${i.title} ${i.event} ${named(i).map((g) => g.name).join(" ")} ${f.game(i)} ${i.date_label} ${f.day(i)} ${f.month(i)}`.toLowerCase();
    return words.every((w) => text.includes(w));
  };
  let shown = $derived(
    app.items
      .filter((i) =>
        (!words.length || matches(i)) && (!from || f.isClip(i) === (from === "clips")) &&
        (!game || f.game(i) === game) && (!tag || i.tags.includes(tag)) && (!kind || i.kind === kind) && (!favorites || i.favorite) &&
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

  // The grid is laid out here instead of in CSS, so the list knows its height without drawing every clip.
  let columns = $derived(Math.max(1, Math.floor((width - SIDE * 2 + GAP) / (205 + GAP))));
  let rowHeight = $derived(Math.ceil((((width - SIDE * 2 - GAP * (columns - 1)) / columns) * 9) / 16) + 74);
  type Line = { key: string; height: number; title?: string; items: Item[] };
  let lines = $derived.by(() => {
    const out: Line[] = [];
    for (const [title, list] of sections) {
      out.push({ key: `t ${title}`, height: title ? 50 : 18, title, items: [] });
      for (let i = 0; i < list.length; i += columns) out.push({ key: `r ${title} ${list[i].id}`, height: rowHeight, items: list.slice(i, i + columns) });
    }
    return out;
  });

  // Choosing several files. Ones hidden by a filter don't count.
  let picked = $state.raw(new Set<number>()), anchor = 0, deleting = $state(false);
  let chosen = $derived(picked.size ? shown.filter((i) => picked.has(i.id)) : []);
  let removable = $derived(chosen.filter((i) => !i.favorite));
  let clips = $derived(chosen.filter((i) => i.kind === "video" && i.status === 1));
  let allFavorite = $derived(chosen.length > 0 && !removable.length);
  function pick(id: number, range: boolean) {
    const next = new Set(picked), from = order.indexOf(anchor), to = order.indexOf(id);
    if (range && from >= 0) for (const i of order.slice(Math.min(from, to), Math.max(from, to) + 1)) next.add(i);
    else if (!next.delete(id)) next.add(id);
    anchor = id;
    picked = next;
  }
  function click(e: MouseEvent, id: number) {
    if (chosen.length || e.ctrlKey || e.shiftKey) pick(id, e.shiftKey);
    else app.viewer = { ids: order, id };
  }
  /** The clip under the mouse and how far along it, for the silent preview. */
  let hover = $state.raw<{ id: number; at: number } | null>(null), renaming = $state(false);
  let skimming = $derived(!renaming && !deleting && !app.viewer && !job.open && !batch.open && hover?.id !== batch.current);
  function skim(e: PointerEvent, item: Item) {
    if (item.kind !== "video" || item.status !== 1 || !(item.duration > 0)) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    hover = { id: item.id, at: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) };
  }
  /** While choosing files, a click on a name chooses too. */
  function pickInstead(e: MouseEvent, id: number) {
    if (!chosen.length && !e.ctrlKey && !e.shiftKey) return false;
    pick(id, e.shiftKey);
    return true;
  }
  async function remove() {
    if (deleting || !removable.length) return;
    deleting = true;
    await binWithToast(removable.map((i) => i.id));
    picked = new Set();
    deleting = false;
  }
  async function removeOne(id: number) {
    if (deleting) return;
    deleting = true;
    if (await binWithToast([id])) picked = new Set([...picked].filter((i) => i !== id));
    deleting = false;
  }
  function keys(e: KeyboardEvent) {
    find(e);
    if (app.viewer || job.open || batch.open || (e.target as HTMLElement).closest("input, select, textarea, dialog")) return;
    if (e.ctrlKey && e.code === "KeyA") { e.preventDefault(); picked = new Set(order); }
    if (e.key === "Escape") picked = new Set();
    if (e.key === "Delete") remove();
  }

  function find(e: KeyboardEvent) {
    if (!e.ctrlKey || e.key.toLowerCase() !== "f" || app.viewer) return;
    e.preventDefault();
    searchBox?.select();
  }
  function clear() {
    search = from = game = kind = "";
    favorites = false;
    tag = 0;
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
    <label class="search"><Search size={16} />
      <input type="text" bind:this={searchBox} bind:value={search} placeholder={t("search")} aria-label={t("search")} spellcheck="false" onkeydown={(e) => e.key === "Escape" && (search = "")} />
      {#if search}<button aria-label={t("clearSearch")} title={t("clearSearch")} onclick={() => { search = ""; searchBox?.focus(); }}><X size={15} /></button>{/if}
    </label>
    <div class="source">
      {#each [["", "sourceAll"], ["recordings", "sourceRec"], ["clips", "sourceClips"]] as const as [value, label] (value)}
        <button class={["btn", { on: from === value }]} aria-pressed={from === value} onclick={() => (from = value)}>{t(label)}</button>
      {/each}
    </div>
    <button class="btn" title={t("surpriseNote")} onclick={surprise}><Dices size={17} />{t("surprise")}</button>
    <i class="break"></i>
    <select class={{ on: game }} bind:value={game} aria-label={t("game")}><option value="">{t("allGames")}</option>{@render names(games)}</select>
    <select class={{ on: kind }} bind:value={kind} aria-label={t("showOnly")}>
      <option value="">{t("everything")}</option><option value="video">{t("videos")}</option><option value="image">{t("images")}</option>
    </select>
    {#if app.tags.length}<select class={{ on: tag }} bind:value={tag} aria-label={t("tags")}><option value={0}>{t("allTags")}</option>{#each app.tags as g (g.id)}<option value={g.id}>{g.name}</option>{/each}</select>{/if}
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

  <div class="list">
    {#if shown.length}
      <Virtual rows={lines} bind:width>
        {#snippet row(line)}
          {#if line.title !== undefined}<h2 style:height="{line.height}px">{line.title}</h2>
          {:else}
            <div class="grid" style:height="{line.height}px" style:grid-template-columns="repeat({columns}, minmax(0, 1fr))">
              {#each line.items as item (item.id)}
                <div class={["card", { picked: picked.has(item.id) }]}>
                  <button class="open" onclick={(e) => click(e, item.id)} onpointermove={(e) => skim(e, item)} onpointerleave={() => (hover = null)} aria-label="{f.label(item)}, {f.day(item)} {item.time_label}">
                    <Thumb {item}>{#if skimming && hover?.id === item.id}<Skim {item} at={hover.at} />{/if}
                      <span class="tags">
                        {#each named(item) as g (g.id)}<span class="chip" style:background={g.color} style:color={textOn(g.color)}>{g.name}</span>{/each}
                        {#if f.isClip(item)}<span class="chip note"><Scissors size={12} />{t("clip")}</span>{/if}
                        {#if item.event}<span class="chip note"><Sparkles size={12} />{item.event}</span>{/if}
                      </span></Thumb>
                  </button>
                  <div class="label"><NameEdit {item} onbusy={(on) => (renaming = on)} onpick={(e) => pickInstead(e, item.id)} /></div>
                  <div class="meta">
                    <span class="dim num">{group === "gDay" ? item.time_label : f.day(item)}, {f.size(item.size)}</span>
                    <button aria-label="{t('showInFolder')}: {f.label(item)}" title={t("showInFolder")} onclick={() => invoke("show_in_folder", { id: item.id })}><FolderOpen size={16} /></button>
                    <button class="bin" disabled={item.favorite || deleting} aria-label="{t('del')}: {f.label(item)}" title={t(item.favorite ? "favoriteLocked" : "toBin")} onclick={() => removeOne(item.id)}><Trash2 size={16} /></button>
                  </div>
                  <button class={["tick", { on: picked.has(item.id), show: chosen.length }]} role="checkbox" aria-checked={picked.has(item.id)} title={t("select")} aria-label="{t('select')}: {f.label(item)}" onclick={(e) => pick(item.id, e.shiftKey)}>
                    {#if picked.has(item.id)}<Check size={18} strokeWidth={3} />{/if}
                  </button>
                  <button class={["star", { fav: item.favorite }]} title={t(item.favorite ? "removeFavorite" : "addFavorite")} aria-label={t(item.favorite ? "removeFavorite" : "addFavorite")} onclick={() => setFavorite(item, !item.favorite)}>
                    <Star size={17} fill={item.favorite ? "currentColor" : "none"} />
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        {/snippet}
      </Virtual>
    {:else if app.loaded}
      <div class="empty">
        {#if filtering}
          <h1>{t("noMatch")}</h1><button class="btn" onclick={clear}>{t("clearFilters")}</button>
        {:else}
          <h1>{t("emptyTitle")}</h1><p class="dim">{t("emptyText")}</p>
        {/if}
      </div>
    {/if}
  </div>
  {#if chosen.length}
    <footer>
      <b class="num">{t("selected", { n: chosen.length, size: f.size(chosen.reduce((s, i) => s + i.size, 0)) })}</b>
      <button class="btn plain" onclick={() => (picked = new Set(order))}>{t("selectAll")}</button>
      <button class="btn plain" onclick={() => (picked = new Set())}>{t("selectNone")}</button>
      <span></span>
      <button class="btn" onclick={() => setFavorites(chosen.map((i) => i.id), !allFavorite)}><Star size={16} fill={allFavorite ? "currentColor" : "none"} />{t(allFavorite ? "removeFavorite" : "addFavorite")}</button>
      <TagMenu items={chosen} />
      <button class="btn" disabled={!clips.length} onclick={() => openBatch(clips.map((i) => i.id))}><Shrink size={16} />{t("compress")}</button>
      <button class="btn danger" disabled={!removable.length || deleting} title={allFavorite ? t("favoriteLocked") : undefined} onclick={remove}><Trash2 size={16} />{t("del")}</button>
    </footer>
  {/if}
</div>

<svelte:window onkeydown={keys} />

<style>
  .lib { height: 100%; display: flex; flex-direction: column; }
  header { display: flex; flex-wrap: wrap; gap: 8px; padding: 14px 20px 12px; border-bottom: 1px solid var(--line); }
  select.on { background: var(--accent-soft); border-color: var(--accent-line); }
  .more { flex-basis: 100%; display: flex; flex-wrap: wrap; gap: 14px; padding-top: 4px; }
  .more label { display: grid; gap: 4px; font-size: 13px; }
  .search { flex: 1; min-width: 200px; max-width: 420px; display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 4px 0 11px; border: 1px solid var(--ctl-line); border-radius: 7px; background: var(--ctl); }
  .search:focus-within { border-color: var(--accent-line); box-shadow: inset 0 0 0 1px var(--accent-line); }
  .search input { flex: 1; min-width: 0; min-height: 0; padding: 0; border: 0; background: none; outline: none; }
  .search :global(svg) { color: var(--dim); }
  .search button { width: 28px; height: 28px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: none; }
  .search button:hover { background: var(--hover); }
  .source { display: flex; margin-left: auto; isolation: isolate; }
  .source .btn { border-radius: 0; margin-left: -1px; }
  .source .btn.on { position: relative; z-index: 1; }
  .source .btn:first-child { border-radius: 7px 0 0 7px; }
  .source .btn:last-child { border-radius: 0 7px 7px 0; }
  .break { flex-basis: 100%; }
  .list { flex: 1; min-height: 0; }
  h2 { padding: 18px 20px 0; }
  .grid { display: grid; gap: 14px; padding: 0 20px; align-content: start; }
  /* Leaves room for the length on the right. */
  .tags { position: absolute; left: 6px; right: 56px; bottom: 6px; display: flex; flex-wrap: wrap-reverse; gap: 4px; max-height: 42px; overflow: hidden; }
  .note { display: flex; align-items: center; gap: 4px; background: rgb(0 0 0 / 0.78); color: #fff; font-weight: 400; }
  .card { position: relative; min-width: 0; }
  .card.picked :global(.thumb) { outline: 3px solid var(--accent-line); outline-offset: -3px; }
  .tick { position: absolute; top: 6px; left: 6px; width: 32px; height: 32px; display: grid; place-items: center; padding: 0; border: 2px solid #fff; border-radius: 7px; background: rgb(0 0 0 / 0.62); color: #fff; opacity: 0; transition: opacity 150ms ease-out; }
  .tick.on { background: var(--accent); color: var(--on-accent); }
  .card:hover .tick, .tick:focus-visible, .tick.show { opacity: 1; }
  footer { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 10px 20px; border-top: 1px solid var(--line); background: var(--side); }
  footer > span { flex: 1; }
  .open { display: grid; width: 100%; padding: 0; border: 0; background: none; text-align: left; border-radius: 7px; }
  .label { margin-top: 4px; padding-left: 5px; }
  .meta { display: flex; align-items: center; gap: 2px; padding-left: 5px; }
  .meta span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta button { width: 30px; height: 28px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: none; color: var(--dim); }
  .meta button:hover:not(:disabled) { background: var(--hover); color: var(--ink); }
  .meta .bin:hover:not(:disabled) { color: var(--bad); }
  .meta button:disabled { opacity: 0.35; }
  .star { position: absolute; top: 6px; right: 6px; width: 32px; height: 32px; display: grid; place-items: center; border: 0; border-radius: 7px; background: rgb(0 0 0 / 0.62); color: #fff; opacity: 0; transition: opacity 150ms ease-out; }
  .card:hover .star, .star:focus-visible, .star.fav { opacity: 1; }
</style>
