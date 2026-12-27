<script lang="ts">
  import { ArrowLeft, Check, FolderOpen, Trash2, Undo2 } from "@lucide/svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { app, setReview } from "./lib/app.svelte";
  import { binWithToast } from "./lib/bin";
  import * as f from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import NameEdit from "./NameEdit.svelte";
  import Media from "./Media.svelte";
  import Thumb from "./Thumb.svelte";

  let stage = $state<"pick" | "go" | "finish">("pick"), by = $state("byMonth"), kind = $state(""), source = $state("");
  let queue = $state<number[]>([]), pos = $state(0);
  let dx = $state(0), dragging = $state(false), leaving = $state(0), zoomed = $state(false), busy = $state(false), renaming = $state(false);
  let from = 0;

  // Favourites never show up here: they are always kept.
  let pool = $derived(app.items.filter((i) => !i.favorite && i.status === 1 && (!source || f.isClip(i) === (source === "clips")) && (!kind || i.kind === kind)));
  let marked = $derived(app.items.filter((i) => i.review === 2 && !i.favorite));
  const bytes = (list: Item[]) => f.size(list.reduce((s, i) => s + i.size, 0));

  const group = (title: string, all: Item[]) => ({ title, all, left: all.filter((i) => !i.review) });
  let groups = $derived.by(() => {
    const name = by === "byMonth" ? f.month : by === "byGameTab" ? f.game : (i: Item) => t(f.sizeKey(i));
    const map = new Map<string, Item[]>();
    for (const i of by === "bySizeTab" ? [...pool].sort((a, b) => b.size - a.size) : pool) {
      const list = map.get(name(i));
      if (list) list.push(i);
      else map.set(name(i), [i]);
    }
    return [...map].map(([title, all]) => group(title, all));
  });
  /** Months sit under their year. The other ways of grouping have just one section. */
  let sections = $derived.by(() => {
    if (by !== "byMonth") return [{ year: null, groups }];
    const years = new Map<string, typeof groups>();
    for (const g of groups) {
      const y = String(new Date(g.all[0].taken * 1000).getFullYear());
      years.set(y, [...(years.get(y) ?? []), g]);
    }
    return [...years].sort((a, b) => +b[0] - +a[0]).map(([y, groups]) => ({ year: group(y, groups.flatMap((g) => g.all)), groups }));
  });
  let everything = $derived(group("", pool));
  let item = $derived(app.items.find((i) => i.id === queue[pos]));

  async function begin(g: { all: Item[]; left: Item[] }) {
    const ids = (g.left.length ? g.left : g.all).map((i) => i.id);
    if (!g.left.length) await setReview(ids, 0);
    queue = ids;
    pos = 0;
    stage = "go";
  }
  async function decide(value: 1 | 2) {
    if (leaving || !item) return;
    leaving = value === 1 ? 1 : -1;
    const id = item.id;
    await Promise.all([setReview([id], value), new Promise((r) => setTimeout(r, 170))]);
    pos++;
    dx = leaving = 0;
    if (pos >= queue.length) stage = "finish";
  }
  async function undo() {
    if (!pos || leaving) return;
    await setReview([queue[pos - 1]], 0);
    pos--;
  }
  async function clean() {
    busy = true;
    await binWithToast(marked.map((i) => i.id));
    busy = false;
    stage = "pick";
  }

  function down(e: PointerEvent) {
    from = e.clientX;
    if (e.button || zoomed || (e.target as HTMLElement).closest("button, input")) return;
    dragging = true;
  }
  function move(e: PointerEvent) { if (dragging) dx = e.clientX - from; }
  function up() {
    if (!dragging) return;
    dragging = false;
    if (Math.abs(dx) > 130) decide(dx > 0 ? 1 : 2);
    else dx = 0;
  }
  // A swipe that ends over the video must not also count as a click on it.
  function swallow(e: MouseEvent) {
    if (Math.abs(e.clientX - from) > 8 && !(e.target as HTMLElement).closest("button, input")) e.stopPropagation();
  }
  function key(e: KeyboardEvent) {
    if (stage !== "go" || (e.target as HTMLElement).closest("input, select")) return;
    // In full screen the arrows move through the video instead.
    if (e.key === "ArrowRight" && !document.fullscreenElement) decide(1);
    if ((e.key === "ArrowLeft" && !document.fullscreenElement) || e.key === "Delete") decide(2);
    if (e.key === "Backspace" || (e.ctrlKey && e.key === "z")) undo();
    if (e.key === "Escape" && !document.fullscreenElement) stage = "pick";
  }
</script>

<svelte:window onkeydown={key} onpointermove={move} onpointerup={up} />

{#if stage === "pick"}
  <div class="pick">
    <header><h1>{t("review")}</h1><p class="dim">{t("reviewIntro")}</p></header>
    {#if marked.length}
      <div class="waiting"><Trash2 size={19} /><b class="num">{t("waiting", { n: marked.length, size: bytes(marked) })}</b><button class="btn" onclick={() => (stage = "finish")}>{t("checkThem")}</button></div>
    {/if}
    <div class="tools">
      <select bind:value={kind} aria-label={t("showOnly")}><option value="">{t("everything")}</option><option value="video">{t("videos")}</option><option value="image">{t("images")}</option></select>
      <select bind:value={source} aria-label={t("showOnly")}><option value="recordings">{t("sourceRec")}</option><option value="clips">{t("sourceClips")}</option><option value="">{t("sourceAll")}</option></select>
      {#each ["byMonth", "byGameTab", "bySizeTab"] as const as k (k)}<button class={["btn", { on: by === k }]} aria-pressed={by === k} onclick={() => (by = k)}>{t(k)}</button>{/each}
      {#if everything.left.length && groups.length > 1}<button class="btn all" onclick={() => begin(everything)}>{t("reviewAll", { n: everything.left.length })}</button>{/if}
    </div>
    <div class="groups">
      {#each sections as { year, groups } (year?.title)}
        {#if year}
          <div class="year"><h2>{year.title}</h2><span class="dim num">{year.left.length ? t("leftCount", { n: year.left.length, size: bytes(year.left) }) : t("allDone")}</span>
            {#if year.left.length && groups.length > 1}<button class="btn plain" onclick={() => begin(year)}>{t("reviewYear", { y: year.title })}</button>{/if}</div>
        {/if}
      {#each groups as g (g.title)}
        <button class="group" onclick={() => begin(g)}>
          <span class="pics">{#each g.all.slice(0, 3) as i (i.id)}<Thumb item={i} />{/each}</span>
          <span class="name"><strong>{g.title}</strong><span class="dim num">{g.left.length ? t("leftCount", { n: g.left.length, size: bytes(g.left) }) : t("allDone")}</span></span>
          <span class="go">{#if !g.left.length}<Check size={18} />{t("reviewAgain")}{/if}</span>
        </button>
      {/each}
      {/each}
      {#if app.loaded && !groups.length}<p class="dim">{t("emptyTitle")}</p>{/if}
    </div>
  </div>
{:else if stage === "go"}
  <div class="session">
    <header>
      <button class="btn" onclick={() => (stage = "pick")}><ArrowLeft size={17} />{t("stop")}</button>
      <b class="num">{t("progress", { n: pos + 1, total: queue.length })}</b>
      <span class="dim">{t("nothingDeletedYet")}</span>
    </header>
    {#if item}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="stage" onpointerdown={down} onclickcapture={swallow}>
        {#key item.id}
          <div class={["slide", { dragging }]} style:transform="translateX({leaving ? leaving * 900 : dx}px) rotate({leaving ? leaving * 8 : dx / 60}deg)" style:opacity={leaving ? 0 : 1}>
            {#if renaming}<div class="closed"></div>{:else}<Media {item} autoplay review loop bind:zoomed />{/if}
            {#if dx > 40 || leaving > 0}<span class="tag keep"><Check size={26} />{t("keep")}</span>{/if}
            {#if dx < -40 || leaving < 0}<span class="tag del"><Trash2 size={24} />{t("del")}</span>{/if}
          </div>
        {/key}
      </div>
      <div class="info"><button class="btn plain icon" aria-label={t("showInFolder")} title="{t('showInFolder')}: {item.path}" onclick={() => invoke("show_in_folder", { id: item!.id })}><FolderOpen size={18} /></button>{#key item.id}<NameEdit {item} full onbusy={(on) => (renaming = on)} />{/key}<span class="dim num">{f.game(item)}, {f.day(item)} {item.time_label}, {f.size(item.size)}</span></div>
    {/if}
    <footer>
      <button class="btn danger big" onclick={() => decide(2)}><Trash2 size={20} />{t("del")}</button>
      <button class="btn big" disabled={!pos} onclick={undo}><Undo2 size={18} />{t("undo")}</button>
      <button class="btn primary big" onclick={() => decide(1)}><Check size={21} />{t("keep")}</button>
    </footer>
    <p class="dim hint">{t("reviewKeys")}</p>
  </div>
{:else}
  <div class="pick">
    <header><h1>{t("finishTitle")}</h1><p class="dim">{t(marked.length ? "finishText" : "finishNone")}</p></header>
    <div class="marked">
      {#each marked as i (i.id)}
        <button onclick={() => setReview([i.id], 1)} aria-label="{t('keepAfterAll')}: {f.label(i)}"><Thumb item={i}><span class="again"><Check size={18} />{t("keepAfterAll")}</span></Thumb><span class="label">{f.label(i)}</span><span class="dim num">{f.size(i.size)}</span></button>
      {/each}
    </div>
    <div class="bar">
      {#if marked.length}
        <div><b class="num">{t("waiting", { n: marked.length, size: bytes(marked) })}</b><p class="dim">{t("binNote")}</p></div>
        <button class="btn big" onclick={() => (stage = "pick")}>{t("back")}</button>
        <button class="btn danger big" disabled={busy} onclick={clean}><Trash2 size={18} />{t("toBin")}</button>
      {:else}<button class="btn primary big" onclick={() => (stage = "pick")}>{t("done")}</button>{/if}
    </div>
  </div>
{/if}

<style>
  .pick { height: 100%; display: flex; flex-direction: column; gap: 14px; padding: 16px 20px 0; }
  .tools { display: flex; gap: 8px; flex-wrap: wrap; }
  .waiting { display: flex; align-items: center; gap: 12px; padding: 10px 12px 10px 16px; border: 1px solid var(--bad); border-radius: 9px; background: var(--bad-soft); }
  .waiting .btn { margin-left: auto; }
  .groups { flex: 1; overflow-y: auto; padding: 2px 2px 20px; }
  .all { margin-left: auto; }
  .year { display: flex; align-items: center; gap: 12px; min-height: 36px; margin-top: 14px; padding: 0 10px; border-bottom: 1px solid var(--line); }
  .year:first-child { margin-top: 0; }
  .year h2 { font-size: 18px; }
  .year .btn { margin-left: auto; }
  .group { width: 100%; display: grid; grid-template-columns: 236px minmax(0, 1fr) auto; gap: 18px; align-items: center; padding: 10px; border: 0; border-radius: 9px; background: none; text-align: left; }
  .group:hover { background: var(--side); }
  .pics { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; }
  .pics :global(.len) { display: none; }
  .name { display: grid; }
  .name strong { font-size: 15px; font-weight: 600; }
  .go { display: flex; gap: 6px; align-items: center; color: var(--ok); }
  .session { height: 100%; display: flex; flex-direction: column; padding: 14px 20px; overflow: hidden; }
  .session header { display: flex; align-items: center; gap: 14px; }
  .stage { flex: 1; min-height: 0; padding: 12px 0; touch-action: none; }
  .slide { position: relative; height: 100%; transition: transform 200ms cubic-bezier(0.16, 1, 0.3, 1), opacity 170ms ease-out; }
  .slide.dragging { transition: none; }
  .tag { position: absolute; top: 22px; display: flex; gap: 8px; align-items: center; padding: 8px 18px; border-radius: 9px; font-size: 20px; font-weight: 700; pointer-events: none; }
  .tag.keep { left: 22px; background: var(--ok); color: var(--bg); }
  .tag.del { right: 22px; background: var(--bad); color: var(--on-bad); }
  .info { display: flex; gap: 8px; align-items: center; justify-content: center; max-width: none; padding-bottom: 10px; }
  .info :global(input) { max-width: 420px; }
  .closed { height: 100%; border-radius: 9px; background: #0b0c0e; }
  .info span { flex: none; }
  .session footer { display: flex; justify-content: center; gap: 12px; margin-top: auto; }
  .session footer .danger, .session footer .primary { min-width: 170px; }
  .hint { text-align: center; max-width: none; padding-top: 10px; font-size: 13px; }
  .marked { flex: 1; overflow-y: auto; padding: 2px; display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 16px 12px; align-content: start; }
  .marked button { display: grid; padding: 0; border: 0; background: none; text-align: left; border-radius: 7px; min-width: 0; }
  .label { font-weight: 600; margin-top: 5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .again { position: absolute; inset: 0; display: flex; gap: 7px; align-items: center; justify-content: center; background: rgb(0 0 0 / 0.66); color: #fff; font-weight: 600; opacity: 0; transition: opacity 150ms ease-out; }
  .marked button:hover .again, .marked button:focus-visible .again { opacity: 1; }
  .bar { display: flex; align-items: center; gap: 10px; padding: 12px 20px; margin: 0 -20px; border-top: 1px solid var(--line); }
  .bar div { margin-right: auto; }
</style>
