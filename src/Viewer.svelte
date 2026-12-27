<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ArrowLeft, Camera, ChevronLeft, ChevronRight, Dices, Download, FolderOpen, Link, Minimize, Pencil, Shapes, Sparkles, Star, Trash2 } from "@lucide/svelte";
  import { app, replace, setFavorite, setMarks, setTrim, surprise } from "./lib/app.svelte";
  import { binWithToast } from "./lib/bin";
  import { batch } from "./lib/batch.svelte";
  import * as f from "./lib/format";
  import { errorText, t } from "./lib/i18n";
  import { ask, job } from "./lib/job.svelte";
  import { stage, toggleFull, wake } from "./lib/playback.svelte";
  import { textOn } from "./lib/theme";
  import { bake, parse, type Mark } from "./lib/marks";
  import type { Highlight, Item } from "./lib/types";
  import { onDestroy, untrack } from "svelte";
  import ExportPanel from "./ExportPanel.svelte";
  import Loudness from "./Loudness.svelte";
  import MarkBar from "./MarkBar.svelte";
  import MarkLayer from "./MarkLayer.svelte";
  import Media from "./Media.svelte";
  import Player from "./Player.svelte";
  import SendBox from "./SendBox.svelte";
  import TagMenu from "./TagMenu.svelte";
  import Timeline from "./Timeline.svelte";

  let item = $derived(app.items.find((i) => i.id === app.viewer?.id));
  let at = $derived(app.viewer ? app.viewer.ids.indexOf(app.viewer.id) : -1);
  let editable = $derived(item?.kind === "video" && item.status === 1 && item.duration > 0);
  let name = $state(""), error = $state(""), nameBox = $state<HTMLInputElement>();
  /** Closed while Windows renames or moves the file, because an open file can't be changed. */
  let busy = $state(false);
  let released = $derived(busy || (batch.current !== null && batch.current === app.viewer?.id) || (job.running && job.kind === "replace" && job.request?.item.id === app.viewer?.id));
  let start = $state(0), end = $state(0), time = $state(0), volume = $state(1), mic = $state(1), chat = $state(1);
  let marks = $state.raw<Mark[]>([]), selected = $state<number | null>(null), drawing = $state(false), highlight = $state.raw<Highlight | null>(null);
  let player = $state<Player>(), media = $state<HTMLDivElement>();

  $effect(() => { if (app.viewer && !item && !released) app.viewer = null; });
  let unsaved: { id: number; a: number; b: number } | null = null, trimTimer = 0;
  function saveTrim() {
    clearTimeout(trimTimer);
    if (unsaved) setTrim(unsaved.id, unsaved.a, unsaved.b);
    unsaved = null;
    clearTimeout(markTimer);
    if (unsavedMarks) setMarks(unsavedMarks.id, unsavedMarks.json);
    unsavedMarks = null;
  }
  let unsavedMarks: { id: number; json: string } | null = null, markTimer = 0;
  // Start fresh for each file, but not when the same file is merely renamed or read again.
  // The length arrives a moment after a new file is found.
  let shown = $derived(item && `${item.id} ${item.duration}`);
  $effect.pre(() => {
    if (!shown) return;
    untrack(() => {
      saveTrim();
      name = f.label(item!);
      error = "";
      const trimmed = item!.trim_end > 0 && item!.trim_end <= item!.duration + 0.05;
      time = 0;
      start = trimmed ? item!.trim_start : 0;
      end = trimmed ? Math.min(item!.trim_end, item!.duration) : item!.duration;
      volume = mic = chat = 1;
      marks = parse(item!.marks);
      selected = highlight = null;
      drawing = false;
    });
  });

  // Remembers the handles a moment after they stop moving, or at once when leaving the file.
  $effect(() => {
    const from = start, to = end, i = untrack(() => item);
    if (!i || i.kind !== "video" || !(i.duration > 0)) return;
    const [a, b] = from < 0.05 && i.duration - to < 0.05 ? [0, 0] : [from, to];
    clearTimeout(trimTimer);
    unsaved = a === i.trim_start && b === i.trim_end ? null : { id: i.id, a, b };
    if (unsaved) trimTimer = window.setTimeout(saveTrim, 400);
  });
  $effect(() => {
    const json = marks.length ? JSON.stringify(marks) : "", i = untrack(() => item);
    if (!i || i.kind !== "video") return;
    clearTimeout(markTimer);
    unsavedMarks = json === i.marks ? null : { id: i.id, json };
    if (unsavedMarks) markTimer = window.setTimeout(saveTrim, 400);
  });
  let suggested = $derived(highlight && item && start < 0.05 && item.duration - end < 0.05 ? highlight : null);
  function useHighlight() {
    ({ start, end } = highlight!);
    player?.pause();
    player?.seek(start);
  }
  onDestroy(saveTrim);
  function draw() {
    drawing = !drawing;
    selected = null;
  }
  function markStart() {
    if (time > end - 0.5) return;
    start = time;
    player?.say(t("startHere"));
  }
  function markEnd() {
    if (time < start + 0.5) return;
    end = time;
    player?.say(t("endHere"));
  }

  function step(by: number) {
    const id = app.viewer?.ids[at + by];
    if (id !== undefined && app.viewer) app.viewer = { ...app.viewer, id };
    wake();
  }
  /** Moving the position keeps the video playing. Moving a handle stops it, to show the exact frame. */
  function jump(to: number, head: boolean) {
    if (!head || to < start || to >= end) player?.pause();
    player?.seek(to);
  }
  async function rename() {
    if (!item || released) return;
    const wanted = name.trim();
    if (wanted === f.label(item) || wanted === item.name) { name = f.label(item); error = ""; return; }
    busy = true;
    try {
      const done = await invoke<Item>("rename_item", { id: item.id, name: wanted });
      replace(done);
      name = f.label(done);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
    busy = false;
  }
  function nameKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") nameBox?.blur();
    if (e.key === "Escape") { name = f.label(item!); error = ""; nameBox?.blur(); }
  }
  async function remove() {
    const { ids } = app.viewer!, gone = item!.id, next = ids[at + 1] ?? ids[at - 1];
    busy = true;
    if (await binWithToast([gone])) app.viewer = next === undefined ? null : { ids: ids.filter((i) => i !== gone), id: next };
    busy = false;
  }
  /** A short name to start from. Clips keep the name their owner gave them. */
  function shortName(tag: string) {
    const base = f.label(item!);
    return base.endsWith(` ${tag}`) ? base : `${base} ${tag}`;
  }
  function picture(tag: string) {
    player?.pause();
    ask("save", { item: item!, options: { marks: bake(marks.filter((m) => m.start <= time && m.end >= time), item!, true) }, trimmed: false, summary: null, format: "picture", at: time }, shortName(tag));
  }
  function key(e: KeyboardEvent) {
    if (job.open || (e.target as HTMLElement).closest("input, select, textarea")) return;
    if (e.key === "Escape" && !document.fullscreenElement) {
      if (drawing) return void (drawing = false);
      app.viewer = null;
    }
    if (e.key === "Delete" && drawing && selected !== null) { marks = marks.filter((m) => m.id !== selected); selected = null; }
    // In a video the arrows move through the video itself.
    const picture = item?.kind === "image";
    if (e.key === "PageUp" || (picture && e.key === "ArrowLeft")) { e.preventDefault(); step(-1); }
    if (e.key === "PageDown" || (picture && e.key === "ArrowRight")) { e.preventDefault(); step(1); }
    if (picture && !e.ctrlKey && !e.repeat && (e.code === "KeyF" || e.key === "F11")) { e.preventDefault(); toggleFull(media!); }
    if (editable && !released && !e.ctrlKey && !e.altKey && !e.repeat) {
      if (e.code === "KeyI") markStart();
      if (e.code === "KeyO") markEnd();
    }
    if (e.key === "F2") { e.preventDefault(); nameBox?.focus(); }
  }
  let info = $derived(item && [
    f.game(item), item.event, `${item.date_label} ${item.time_label}`, f.size(item.size),
    item.width && `${item.width} × ${item.height}${item.fps ? `, ${Math.round(item.fps)} fps` : ""}`,
    item.codec && f.codec(item) + (item.hdr ? " HDR" : ""),
  ].filter(Boolean).join("  ·  "));
  const isHdrPicture = (i: Item) => ["jxr", "wdp", "exr"].includes(i.ext);
</script>

<svelte:window onkeydown={key} />

<div class="viewer">
  {#if item}
    <header>
      <button class="btn" onclick={() => (app.viewer = null)}><ArrowLeft size={17} />{t("back")}</button>
      <label class={["name", { bad: error }]} title={t("editName")}>
        <span class="size" aria-hidden="true">{name || " "}</span>
        <input type="text" bind:this={nameBox} bind:value={name} onfocus={(e) => e.currentTarget.select()} onblur={rename} onkeydown={nameKey} maxlength="150" spellcheck="false" aria-label={t("newName")} aria-invalid={!!error} aria-describedby="name-error" />
        <Pencil size={15} />
      </label>
      <span class="steps">
        {#if app.viewer?.play}<button class="btn" title={t("surpriseNote")} onclick={surprise}><Dices size={17} />{t("surprise")}</button>{/if}
        <button class="btn icon" disabled={at <= 0} aria-label={t("previous")} title="{t('previous')} (Page Up)" onclick={() => step(-1)}><ChevronLeft size={19} /></button>
        <button class="btn icon" disabled={at >= app.viewer!.ids.length - 1} aria-label={t("next")} title="{t('next')} (Page Down)" onclick={() => step(1)}><ChevronRight size={19} /></button>
      </span>
    </header>
    <p class="error" id="name-error" role="alert">{error}</p>
    <div class="body">
      <div class="left">
        <div class="media" bind:this={media} data-fullscreen>
          {#if !released}{#key item.id}
            {#if editable}<Player bind:this={player} {item} autoplay={app.settings.autoplay || app.viewer?.play} range={{ start, end }} gain={volume} {mic} {chat} arrows bind:time>
              {#snippet overlay()}{#if marks.length}<MarkLayer item={item!} bind:marks bind:selected {time} editing={drawing && !stage.full} />{/if}{/snippet}
            </Player>{:else}<Media {item} autoplay={app.settings.autoplay} arrows />{/if}
          {/key}{:else}<div class="wait"></div>{/if}
          {#if stage.full}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class={["over", { idle: stage.idle }]} onmousedown={(e) => e.preventDefault()}>
              <p><b>{f.label(item)}</b><span class="num">{t("progress", { n: at + 1, total: app.viewer!.ids.length })}</span></p>
              {#if item.kind === "image"}<button class="leave" data-stay aria-label={t("exitFull")} title="{t('exitFull')} (F)" onclick={() => toggleFull(media!)}><Minimize size={22} /></button>{/if}
              {#if at > 0}<button class="prev" data-stay aria-label={t("previous")} title="{t('previous')} (Page Up)" onclick={() => step(-1)}><ChevronLeft size={34} /></button>{/if}
              {#if at < app.viewer!.ids.length - 1}<button class="next" data-stay aria-label={t("next")} title="{t('next')} (Page Down)" onclick={() => step(1)}><ChevronRight size={34} /></button>{/if}
            </div>
          {/if}
        </div>
        {#if editable}
          {#key item.id}<Timeline {item} bind:start bind:end {time} highlight={drawing ? null : suggested} onseek={jump} />
            {#if drawing}<MarkBar {item} bind:marks bind:selected {time} ondone={draw} onseek={(to) => { player?.pause(); player?.seek(to); }} />
            {:else if item.audio_tracks}<Loudness {item} {start} {end} {time} onseek={(to) => jump(to, true)} onhighlight={(part) => (highlight = part)} />{/if}{/key}
          {#if !drawing}<div class="row">
            <button class="btn" title="{t('startHere')} (I)" onclick={markStart} disabled={time > end - 0.5}>{t("startHere")}</button>
            <button class="btn" title="{t('endHere')} (O)" onclick={markEnd} disabled={time < start + 0.5}>{t("endHere")}</button>
            <span class="num">{t("keeping", { n: f.clock(end - start), total: f.clock(item.duration) })}</span>
            {#if start > 0 || end < item.duration}<button class="btn plain" onclick={() => { start = 0; end = item!.duration; }}>{t("wholeVideo")}</button>{/if}
            {#if suggested}<button class="btn" title="{t('highlight', { a: f.clock(suggested.start), b: f.clock(suggested.end) })}. {t(suggested.known ? 'highlightKnown' : 'highlightLoud')}" onclick={useHighlight}><Sparkles size={16} /><span class="words">{t("highlight", { a: f.clock(suggested.start), b: f.clock(suggested.end) })}</span></button>{/if}
            <button class={["btn push", { on: marks.length }]} title="{t('draw')}. {t('drawNote')}" onclick={draw}><Shapes size={16} /><span class="words">{t("draw")}</span>{#if marks.length}<span class="num">{marks.length}</span>{/if}</button>
            <button class="btn" title={t("saveFrame")} onclick={() => picture(t("sFrame"))}><Camera size={16} /><span class="words">{t("saveFrame")}</span></button>
          </div>{/if}
        {/if}
        <footer>
          <p class="dim num">{info}</p>
          <div class="acts">
          <button class={["btn plain", { on: item.favorite }]} aria-pressed={item.favorite} onclick={() => setFavorite(item!, !item!.favorite)}><Star size={16} fill={item.favorite ? "currentColor" : "none"} />{t("favorite")}</button>
          <TagMenu items={[item]} plain />
          <button class="btn plain" title={t("showInFolder")} onclick={() => invoke("show_in_folder", { id: item!.id })}><FolderOpen size={16} /><span class="words">{t("showInFolder")}</span></button>
          <button class="btn plain del" disabled={item.favorite || released} title={item.favorite ? t("favoriteLocked") : undefined} onclick={remove}><Trash2 size={16} />{t("del")}</button>
          <span class="mine">{#each app.tags.filter((g) => item!.tags.includes(g.id)) as g (g.id)}<span class="chip" style:background={g.color} style:color={textOn(g.color)}>{g.name}</span>{/each}</span>
          </div>
        </footer>
      </div>
      <aside>
        {#if editable}{#key item.id}<ExportPanel {item} {start} {end} bind:volume bind:mic bind:chat {marks} {shortName} />{/key}
        {:else if item.kind === "image"}
          <div class="picture">
            <SendBox path={item.path} title={t("dragMe")} note={f.size(item.size)} thumb={item.thumb} />
            {#if isHdrPicture(item)}
              <button class="btn primary big" onclick={() => picture(t("sJpeg"))}><Download size={18} />{t("saveJpeg")}</button>
              <p class="dim">{t("jpegNote")}</p>
            {/if}
            <button class={["btn big", { primary: !isHdrPicture(item) }]} onclick={() => ask("link", { item: item!, options: {}, trimmed: false, summary: null })}><Link size={18} />{t("getLink")}</button>
            <p class="dim">{t("linkNote")}</p>
          </div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<style>
  .viewer { position: absolute; inset: 0; background: var(--bg); display: flex; flex-direction: column; padding: 14px 20px 14px; }
  header { display: flex; align-items: center; gap: 10px; }
  /* The hidden text gives the box the width of the name while typing. */
  .name { position: relative; min-width: 60px; max-width: 60%; display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 10px; border: 1px solid transparent; border-radius: 7px; font-size: 17px; font-weight: 600; transition: background 150ms ease-out; }
  .name:hover { background: var(--hover); }
  .name:focus-within { background: var(--ctl); border-color: var(--accent-line); box-shadow: inset 0 0 0 1px var(--accent-line); }
  .name.bad { border-color: var(--bad); }
  .name .size { visibility: hidden; white-space: pre; overflow: hidden; }
  .name input { position: absolute; left: 10px; width: calc(100% - 43px); min-height: 0; border: 0; border-radius: 0; padding: 0; background: none; font: inherit; outline: none; text-overflow: ellipsis; cursor: text; }
  .name :global(svg) { color: var(--dim); }
  .steps { margin-left: auto; display: flex; gap: 6px; }
  .error { color: var(--bad); min-height: 10px; padding: 2px 0; max-width: none; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 284px; gap: 20px; }
  .left { min-height: 0; display: flex; flex-direction: column; gap: 10px; }
  /* A narrow window leaves room for the video by showing only the pictures on some buttons. */
  .left { container-type: inline-size; }
  @container (max-width: 640px) { .words { display: none; } }
  .media { flex: 1; min-height: 0; }
  .media:fullscreen { background: #000; }
  .media:fullscreen :global(.pic) { border-radius: 0; background: #000; }
  /* Sits on top of the file in full screen and lets clicks through between its buttons. */
  .over { position: absolute; inset: 0; pointer-events: none; color: #fff; transition: opacity 200ms ease-out; }
  .over.idle { opacity: 0; }
  .over p { display: flex; gap: 16px; align-items: baseline; max-width: none; padding: 18px 80px 40px 28px; background: linear-gradient(rgb(0 0 0 / 0.72), transparent); font-size: 17px; }
  .over b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .over span { flex: none; font-size: 14px; }
  .over button { position: absolute; display: grid; place-items: center; width: 56px; height: 56px; padding: 0; border: 0; border-radius: 50%; background: rgb(0 0 0 / 0.5); pointer-events: auto; }
  .over button:hover { background: rgb(60 64 72 / 0.85); }
  .over button:focus-visible { outline-color: #fff; }
  .over.idle button { pointer-events: none; }
  .prev, .next { top: calc(50% - 28px); }
  .prev { left: 24px; }
  .next { right: 24px; }
  .over .leave { top: 12px; right: 24px; width: 44px; height: 44px; }
  .wait { height: 100%; border-radius: 9px; background: #0b0c0e; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .push { margin-left: auto; }
  footer { border-top: 1px solid var(--line); padding-top: 8px; }
  footer p { max-width: none; white-space: pre-wrap; font-size: 13px; }
  .acts { display: flex; margin: 2px 0 0 -13px; }
  @media (max-width: 920px) { .acts { margin-left: -8px; } .acts .btn { padding: 0 8px; gap: 6px; } }
  .mine { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; margin-left: auto; max-height: 36px; overflow: hidden; }
  .picture { display: grid; gap: 10px; }
  .del { color: var(--bad); }
  aside { min-height: 0; }
</style>
