<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { app } from "./lib/app.svelte";
  import * as f from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Disk, Item } from "./lib/types";

  let disks = $state.raw<Disk[]>([]);
  $effect(() => {
    void app.items.length;
    invoke<Disk[]>("disk_space").then((d) => (disks = d)).catch(() => {});
  });

  let videos = $derived(app.items.filter((i) => i.kind === "video"));
  let pictures = $derived(app.items.length - videos.length);
  const seconds = (list: Item[]) => list.reduce((s, i) => s + i.duration, 0);
  const bytes = (list: Item[]) => list.reduce((s, i) => s + i.size, 0);
  let total = $derived(seconds(videos));

  /** Everything on a drive: these files, whatever else is there, and free space. */
  let drives = $derived(disks.map((d) => {
    const mine = Math.min(bytes(app.items.filter((i) => i.path.toLowerCase().startsWith(d.drive.toLowerCase()))), d.total - d.free);
    return { ...d, mine, other: d.total - d.free - mine };
  }));

  let measure = $state<"time" | "size" | "count">("time");
  const value = { time: seconds, size: bytes, count: (l: Item[]) => l.length };
  const words = { time: f.span, size: f.size, count: (n: number) => t("nVideos", { n }) };
  let games = $derived.by(() => {
    const map = new Map<string, Item[]>();
    for (const i of videos) map.set(f.game(i), [...(map.get(f.game(i)) ?? []), i]);
    const all = [...map].map(([name, list]) => ({ name, list, amount: value[measure](list) })).sort((a, b) => b.amount - a.amount);
    const rest = all.slice(8).flatMap((g) => g.list);
    return rest.length ? [...all.slice(0, 8), { name: t("otherGames", { n: all.length - 8 }), list: rest, amount: value[measure](rest) }] : all;
  });
  let most = $derived(Math.max(1, ...games.map((g) => g.amount)));

  let months = $derived.by(() => {
    const now = new Date(), key = (d: Date) => d.getFullYear() * 12 + d.getMonth(), last = key(now);
    const sums = new Map<number, Item[]>();
    for (const i of videos) {
      const k = key(new Date(i.taken * 1000));
      if (k > last - 12) sums.set(k, [...(sums.get(k) ?? []), i]);
    }
    const short = new Intl.DateTimeFormat(app.settings.lang === "bg" ? "bg-BG" : "en-GB", { month: "short" });
    const long = new Intl.DateTimeFormat(app.settings.lang === "bg" ? "bg-BG" : "en-GB", { month: "long", year: "numeric" });
    return Array.from({ length: 12 }, (_, n) => {
      const k = last - 11 + n, day = new Date(Math.floor(k / 12), k % 12, 1), list = sums.get(k) ?? [];
      return { k, short: short.format(day), long: long.format(day), amount: seconds(list), count: list.length };
    });
  });
  let tallest = $derived(Math.max(1, ...months.map((m) => m.amount)));
  let over = $state<number | null>(null);
  let pointed = $derived(months.find((m) => m.k === over));

  const top = (by: (i: Item) => number) => videos.reduce<Item | null>((best, i) => (!best || by(i) > by(best) ? i : best), null);
  let records = $derived([
    { title: t("recLongest"), item: top((i) => i.duration), note: (i: Item) => f.span(i.duration) },
    { title: t("recBiggest"), item: top((i) => i.size), note: (i: Item) => f.size(i.size) },
    { title: t("recOldest"), item: top((i) => -i.taken), note: (i: Item) => i.date_label },
  ]);
  let hour = $derived.by(() => {
    const hours = Array(24).fill(0);
    for (const i of videos) hours[new Date(i.taken * 1000).getHours()]++;
    return hours.indexOf(Math.max(...hours));
  });
  let busiest = $derived.by(() => {
    const days = new Map<string, number>();
    for (const i of videos) days.set(i.date_label, (days.get(i.date_label) ?? 0) + 1);
    return [...days].reduce((a, b) => (b[1] > a[1] ? b : a), ["", 0]);
  });
  const open = (i: Item) => (app.viewer = { ids: [i.id], id: i.id });
</script>

{#if app.items.length}
  <div class="stats">
    <h1>{t("stats")}</h1>
    <div class="tiles">
      <div class="tile"><span class="dim">{t("statFootage")}</span><b>{f.span(total)}</b></div>
      <div class="tile"><span class="dim">{t("statSpace")}</span><b>{f.size(bytes(app.items))}</b></div>
      <div class="tile"><span class="dim">{t("videos")}</span><b class="num">{videos.length}</b></div>
      <div class="tile"><span class="dim">{t("images")}</span><b class="num">{pictures}</b></div>
      <div class="tile"><span class="dim">{t("statAverage")}</span><b>{f.span(videos.length ? total / videos.length : 0)}</b></div>
      <div class="tile"><span class="dim">{t("favorites")}</span><b class="num">{app.items.filter((i) => i.favorite).length}</b></div>
    </div>

    {#each drives as d (d.drive)}
      <section>
        <h2>{t("statDrive", { drive: d.drive })}</h2>
        <div class="disk" role="img" aria-label="{t('statMine')}: {f.size(d.mine)}. {t('statOther')}: {f.size(d.other)}. {t('statFree')}: {f.size(d.free)}.">
          {#if d.mine}<i class="mine" style:flex-grow={d.mine / d.total} title="{t('statMine')}: {f.size(d.mine)}"></i>{/if}
          <i class="rest" style:flex-grow={d.other / d.total} title="{t('statOther')}: {f.size(d.other)}"></i>
          <i class="free" style:flex-grow={d.free / d.total} title="{t('statFree')}: {f.size(d.free)}"></i>
        </div>
        <p class="key num"><span><i class="mine"></i>{t("statMine")}: <b>{f.size(d.mine)}</b></span><span><i class="rest"></i>{t("statOther")}: {f.size(d.other)}</span><span><i class="free"></i>{t("statFree")}: <b>{f.size(d.free)}</b> / {f.size(d.total)}</span></p>
      </section>
    {/each}

    {#if videos.length}
      <section>
        <header><h2>{t("statGames")}</h2>
          <div class="pick">{#each [["time", "length"], ["size", "size"], ["count", "statCount"]] as const as [m, name] (m)}<button class={["btn", { on: measure === m }]} aria-pressed={measure === m} onclick={() => (measure = m)}>{t(name)}</button>{/each}</div></header>
        <ul class="games">
          {#each games as g (g.name)}
            <li title="{g.name}: {f.span(seconds(g.list))}, {f.size(bytes(g.list))}, {t('nVideos', { n: g.list.length })}">
              <span class="name">{g.name}</span><span class="track"><i style:width="{(g.amount / most) * 100}%"></i></span><span class="num amount">{words[measure](g.amount)}</span>
            </li>
          {/each}
        </ul>
      </section>

      <section>
        <header><h2>{t("statMonths")}</h2><span class="dim num">{pointed ? `${pointed.long}: ${f.span(pointed.amount)}, ${t("nVideos", { n: pointed.count })}` : ""}</span></header>
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <ul class="months" onpointerleave={() => (over = null)}>
          {#each months as m (m.k)}
            <li class={{ on: over === m.k }} onpointerenter={() => (over = m.k)} aria-label="{m.long}: {f.span(m.amount)}, {t('nVideos', { n: m.count })}">
              <span class="col">{#if m.amount === tallest && m.amount > 0}<small class="num">{f.span(m.amount)}</small>{/if}<i style:height="{(m.amount / tallest) * 100}%"></i></span><span class="dim">{m.short}</span>
            </li>
          {/each}
        </ul>
      </section>

      <section>
        <h2>{t("statRecords")}</h2>
        <div class="tiles records">
          {#each records as r (r.title)}
            {#if r.item}<button class="tile" onclick={() => open(r.item!)}><span class="dim">{r.title}</span><b>{r.note(r.item)}</b><span class="cutoff">{f.label(r.item)}</span></button>{/if}
          {/each}
          <div class="tile"><span class="dim">{t("recDay")}</span><b class="num">{busiest[0]}</b><span>{t("nVideos", { n: busiest[1] })}</span></div>
          <div class="tile"><span class="dim">{t("recHour")}</span><b class="num">{hour}:00 – {(hour + 1) % 24}:00</b></div>
        </div>
      </section>
    {/if}
  </div>
{:else if app.loaded}
  <div class="empty"><h1>{t("emptyTitle")}</h1><p class="dim">{t("emptyText")}</p></div>
{/if}

<style>
  .stats { height: 100%; overflow-y: auto; padding: 16px 20px 28px; display: grid; grid-template-columns: minmax(0, 1fr); gap: 26px; align-content: start; }
  section { min-width: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; max-width: 900px; }
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; min-height: 36px; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px; max-width: 900px; }
  .tile { display: grid; align-content: start; gap: 2px; min-width: 0; padding: 12px 14px; border: 0; border-radius: 9px; background: var(--side); text-align: left; }
  .tile b { font-size: 19px; font-weight: 600; }
  button.tile:hover { background: var(--hover); }
  .cutoff { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .disk { display: flex; gap: 2px; height: 20px; border-radius: 4px; overflow: hidden; }
  .disk i { flex: 0 1 0; min-width: 2px; }
  .mine { background: var(--accent-line); }
  .rest { background: var(--ctl-line); }
  .free { background: var(--hover); }
  .key { display: flex; flex-wrap: wrap; gap: 4px 20px; max-width: none; }
  .key i { display: inline-block; width: 11px; height: 11px; margin-right: 7px; border-radius: 3px; }
  .key .free { box-shadow: inset 0 0 0 1px var(--ctl-line); }
  ul { list-style: none; margin: 0; padding: 0; }
  .pick { display: flex; gap: 6px; }
  .games { display: grid; gap: 2px; }
  .games li { display: grid; grid-template-columns: minmax(90px, 190px) minmax(0, 1fr) 120px; gap: 12px; align-items: center; min-height: 30px; padding: 0 6px; border-radius: 6px; }
  .games li:hover { background: var(--side); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .track i { display: block; height: 14px; min-width: 2px; border-radius: 0 4px 4px 0; background: var(--accent-line); }
  .months { display: grid; grid-template-columns: repeat(12, 1fr); }
  .months li { display: grid; gap: 5px; justify-items: center; font-size: 12px; }
  .col { width: 100%; height: 130px; display: flex; flex-direction: column; align-items: center; justify-content: end; padding-top: 18px; border-bottom: 1px solid var(--line); }
  .col i { width: min(24px, 70%); border-radius: 4px 4px 0 0; background: var(--accent-line); }
  .col small { white-space: nowrap; font-size: 12px; }
  .months li.on { background: var(--side); }
</style>
