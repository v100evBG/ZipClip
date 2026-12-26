<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ArrowLeft, Camera, ChevronLeft, ChevronRight, Download, FolderOpen, Link, Pencil, Star, Trash2 } from "@lucide/svelte";
  import { app, refresh, replace, setFavorite, toast } from "./lib/app.svelte";
  import { binWithToast } from "./lib/bin";
  import * as f from "./lib/format";
  import { errorText, exportError, t } from "./lib/i18n";
  import { job, runJob } from "./lib/job.svelte";
  import type { Done, Item, Options } from "./lib/types";
  import { untrack } from "svelte";
  import ExportPanel from "./ExportPanel.svelte";
  import JobStatus from "./JobStatus.svelte";
  import Media from "./Media.svelte";
  import Player from "./Player.svelte";
  import Timeline from "./Timeline.svelte";

  let item = $derived(app.items.find((i) => i.id === app.viewer?.id));
  let at = $derived(app.viewer ? app.viewer.ids.indexOf(app.viewer.id) : -1);
  let editable = $derived(item?.kind === "video" && item.status === 1 && item.duration > 0);
  let name = $state(""), error = $state(""), nameBox = $state<HTMLInputElement>();
  /** Closed while Windows renames or moves the file, because an open file can't be changed. */
  let released = $state(false);
  let start = $state(0), end = $state(0), time = $state(0), volume = $state(1);
  let player = $state<Player>();

  $effect(() => { if (app.viewer && !item && !released) app.viewer = null; });
  // Start fresh for each file, but not when the same file is merely renamed or read again.
  // The length arrives a moment after a new file is found.
  let shown = $derived(item && `${item.id} ${item.duration}`);
  $effect.pre(() => {
    if (!shown) return;
    untrack(() => {
      name = f.label(item!);
      error = "";
      start = time = 0;
      end = item!.duration;
      volume = 1;
    });
  });

  function step(by: number) {
    const id = app.viewer?.ids[at + by];
    if (id !== undefined && app.viewer) app.viewer.id = id;
  }
  async function rename() {
    if (!item || released) return;
    const wanted = name.trim();
    if (wanted === f.label(item) || wanted === item.name) { name = f.label(item); error = ""; return; }
    released = true;
    try {
      const done = await invoke<Item>("rename_item", { id: item.id, name: wanted });
      replace(done);
      name = f.label(done);
      error = "";
    } catch (e) {
      error = errorText(e);
    }
    released = false;
  }
  function nameKey(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") nameBox?.blur();
    if (e.key === "Escape") { name = f.label(item!); error = ""; nameBox?.blur(); }
  }
  async function remove() {
    const { ids } = app.viewer!, gone = item!.id, next = ids[at + 1] ?? ids[at - 1];
    released = true;
    if (await binWithToast([gone])) app.viewer = next === undefined ? null : { ids: ids.filter((i) => i !== gone), id: next };
    released = false;
  }
  async function saveReplace(options: Options, suffix: string) {
    const { ids, id } = app.viewer!;
    released = true;
    const done = await runJob(id, "export_clip", { options, suffix, replace: true });
    if (done) {
      await refresh(true);
      const made = app.items.find((i) => i.path === done.path);
      if (made) {
        job.id = made.id;
        // Only if the user hasn't moved on to something else meanwhile.
        if (app.viewer?.id === id) app.viewer = { ids: done.original_kept ? [...ids, made.id] : ids.map((i) => (i === id ? made.id : i)), id: made.id };
      }
      toast(t(done.original_kept ? "originalKept" : "replaced"), done.original_kept ? undefined : { label: t("openBin"), run: () => invoke("open_recycle_bin") });
    }
    released = false;
  }
  async function picture(suffix: string) {
    player?.pause();
    try {
      const done = await invoke<Done>("save_picture", { id: item!.id, at: time, suffix });
      toast(t("frameSaved"), { label: t("showInFolder"), run: () => invoke("show_made", { path: done.path }) });
    } catch (e) {
      toast(exportError(e));
    }
  }
  function key(e: KeyboardEvent) {
    if ((e.target as HTMLElement).closest("input, select")) return;
    if (e.key === "Escape" && !document.fullscreenElement) app.viewer = null;
    if (e.key === "ArrowLeft") step(-1);
    if (e.key === "ArrowRight") step(1);
    if (e.key === "F2") { e.preventDefault(); nameBox?.focus(); }
  }
  let info = $derived(item && [
    f.game(item), `${item.date_label} ${item.time_label}`, f.size(item.size),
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
        <button class="btn icon" disabled={at <= 0} aria-label={t("previous")} title={t("previous")} onclick={() => step(-1)}><ChevronLeft size={19} /></button>
        <button class="btn icon" disabled={at >= app.viewer!.ids.length - 1} aria-label={t("next")} title={t("next")} onclick={() => step(1)}><ChevronRight size={19} /></button>
      </span>
    </header>
    <p class="error" id="name-error" role="alert">{error}</p>
    <div class="body">
      <div class="left">
        <div class="media">
          {#if !released}{#key item.id}
            {#if editable}<Player bind:this={player} {item} autoplay range={{ start, end }} gain={volume} bind:time />{:else}<Media {item} autoplay />{/if}
          {/key}{:else}<div class="wait"></div>{/if}
        </div>
        {#if editable}
          {#key item.id}<Timeline {item} bind:start bind:end {time} onseek={(to) => { player?.pause(); player?.seek(to); }} />{/key}
          <div class="row">
            <button class="btn" onclick={() => (start = Math.min(time, end - 0.5))} disabled={time > end - 0.5}>{t("startHere")}</button>
            <button class="btn" onclick={() => (end = Math.max(time, start + 0.5))} disabled={time < start + 0.5}>{t("endHere")}</button>
            <span class="num">{t("keeping", { n: f.clock(end - start), total: f.clock(item.duration) })}</span>
            {#if start > 0 || end < item.duration}<button class="btn plain" onclick={() => { start = 0; end = item!.duration; }}>{t("wholeVideo")}</button>{/if}
            <button class="btn push" onclick={() => picture(t("sFrame"))}><Camera size={16} />{t("saveFrame")}</button>
          </div>
        {/if}
        <footer>
          <p class="dim num">{info}</p>
          <button class={["btn plain", { on: item.favorite }]} aria-pressed={item.favorite} onclick={() => setFavorite(item!, !item!.favorite)}><Star size={16} fill={item.favorite ? "currentColor" : "none"} />{t("favorite")}</button>
          <button class="btn plain" onclick={() => invoke("show_in_folder", { id: item!.id })}><FolderOpen size={16} />{t("showInFolder")}</button>
          <button class="btn plain del" disabled={item.favorite || released} title={item.favorite ? t("favoriteLocked") : undefined} onclick={remove}><Trash2 size={16} />{t("del")}</button>
        </footer>
      </div>
      <aside>
        {#if editable}{#key item.id}<ExportPanel {item} {start} {end} bind:volume onreplace={saveReplace} />{/key}
        {:else if item.kind === "image"}
          <JobStatus {item} />
          {#if !job.running}
            {#if isHdrPicture(item)}
              <button class="btn primary big" onclick={() => picture(t("sJpeg"))}><Download size={18} />{t("saveJpeg")}</button>
              <p class="dim">{t("jpegNote")}</p>
            {/if}
            <button class={["btn big", { primary: !isHdrPicture(item) }]} onclick={() => runJob(item!.id, "share_item", { options: {} }, "upload")}><Link size={18} />{t("getLink")}</button>
            <p class="dim">{t("linkNote")}</p>
          {/if}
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
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 268px; gap: 20px; }
  .left { min-height: 0; display: flex; flex-direction: column; gap: 10px; }
  .media { flex: 1; min-height: 0; }
  .wait { height: 100%; border-radius: 9px; background: #0b0c0e; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .push { margin-left: auto; }
  footer { display: flex; flex-wrap: wrap; align-items: center; gap: 2px; border-top: 1px solid var(--line); padding-top: 8px; }
  footer p { margin-right: auto; max-width: none; white-space: pre-wrap; font-size: 13px; }
  .del { color: var(--bad); }
  aside { overflow-y: auto; padding: 2px 6px 2px 2px; display: flex; flex-direction: column; gap: 10px; }
</style>
