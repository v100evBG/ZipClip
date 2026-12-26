<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { ArrowLeft, ChevronLeft, ChevronRight, FolderOpen, Pencil, Star, Trash2 } from "@lucide/svelte";
  import { app, replace, setFavorite } from "./lib/app.svelte";
  import { binWithToast } from "./lib/bin";
  import * as f from "./lib/format";
  import { errorText, t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import Media from "./Media.svelte";

  let item = $derived(app.items.find((i) => i.id === app.viewer?.id));
  let at = $derived(app.viewer ? app.viewer.ids.indexOf(app.viewer.id) : -1);
  let editing = $state(false), draft = $state(""), error = $state("");
  /** Closed while Windows renames or moves the file, because an open file can't be changed. */
  let released = $state(false);

  $effect(() => { if (app.viewer && !item && !released) app.viewer = null; });

  function step(by: number) {
    const id = app.viewer?.ids[at + by];
    if (id === undefined || !app.viewer) return;
    editing = false;
    app.viewer.id = id;
  }
  function edit() {
    draft = item!.name;
    error = "";
    editing = true;
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    released = true;
    try {
      replace(await invoke<Item>("rename_item", { id: item!.id, name: draft }));
      editing = false;
    } catch (err) {
      error = errorText(err);
    }
    released = false;
  }
  async function remove() {
    const { ids } = app.viewer!, gone = item!.id, next = ids[at + 1] ?? ids[at - 1];
    released = true;
    if (await binWithToast([gone])) app.viewer = next === undefined ? null : { ids: ids.filter((i) => i !== gone), id: next };
    released = false;
  }
  function focusAll(el: HTMLInputElement) { el.focus(); el.select(); }
  function key(e: KeyboardEvent) {
    if (editing) { if (e.key === "Escape") editing = false; return; }
    if ((e.target as HTMLElement).closest("input, select")) return;
    if (e.key === "Escape" && !document.fullscreenElement) app.viewer = null;
    if (e.key === "ArrowLeft") step(-1);
    if (e.key === "ArrowRight") step(1);
    if (e.key === "F2") edit();
  }
</script>

<svelte:window onkeydown={key} />

<div class="viewer">
  {#if item}
    <header>
      <button class="btn" onclick={() => (app.viewer = null)}><ArrowLeft size={17} />{t("back")}</button>
      {#if editing}
        <form onsubmit={save}>
          <input type="text" bind:value={draft} {@attach focusAll} maxlength="150" aria-label={t("newName")} aria-invalid={!!error} aria-describedby="name-error" />
          <button class="btn primary">{t("save")}</button>
          <button type="button" class="btn" onclick={() => (editing = false)}>{t("cancel")}</button>
        </form>
      {:else}
        <h1 title={item.name}>{f.label(item)}</h1>
        <button class="btn" onclick={edit}><Pencil size={16} />{t("rename")}</button>
      {/if}
      <span class="steps">
        <button class="btn icon" disabled={at <= 0} aria-label={t("previous")} title={t("previous")} onclick={() => step(-1)}><ChevronLeft size={19} /></button>
        <button class="btn icon" disabled={at >= app.viewer!.ids.length - 1} aria-label={t("next")} title={t("next")} onclick={() => step(1)}><ChevronRight size={19} /></button>
      </span>
    </header>
    <p class="error" id="name-error" role="alert">{editing ? error : ""}</p>
    <div class="body">
      <div class="media">{#if !released}{#key item.id}<Media {item} autoplay />{/key}{/if}</div>
      <aside>
        <button class={["btn", { on: item.favorite }]} aria-pressed={item.favorite} onclick={() => setFavorite(item!, !item!.favorite)}><Star size={17} fill={item.favorite ? "currentColor" : "none"} />{t(item.favorite ? "removeFavorite" : "addFavorite")}</button>
        <button class="btn" onclick={() => invoke("show_in_folder", { id: item!.id })}><FolderOpen size={17} />{t("showInFolder")}</button>
        <button class="btn danger" disabled={item.favorite} onclick={remove}><Trash2 size={17} />{t("toBin")}</button>
        {#if item.favorite}<p class="dim">{t("favoriteLocked")}</p>{/if}
        <dl>
          <dt>{t("game")}</dt><dd>{f.game(item)}</dd>
          <dt>{t("date")}</dt><dd class="num">{item.date_label} {item.time_label}</dd>
          <dt>{t("size")}</dt><dd class="num">{f.size(item.size)}</dd>
          {#if item.kind === "video"}<dt>{t("length")}</dt><dd class="num">{f.clock(item.duration)}</dd>{/if}
          {#if item.width}<dt>{t("resolution")}</dt><dd class="num">{item.width} × {item.height}{item.fps ? `, ${Math.round(item.fps)} fps` : ""}</dd>{/if}
          <dt>{t(item.kind === "video" ? "codec" : "file")}</dt><dd>{f.codec(item)}{item.hdr ? ", HDR" : ""}</dd>
        </dl>
      </aside>
    </div>
  {/if}
</div>

<style>
  .viewer { position: absolute; inset: 0; background: var(--bg); display: flex; flex-direction: column; padding: 14px 20px 20px; }
  header { display: flex; align-items: center; gap: 12px; }
  h1 { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 17px; }
  form { display: flex; gap: 8px; flex: 1; }
  form input { flex: 1; min-width: 80px; }
  .steps { margin-left: auto; display: flex; gap: 6px; }
  .error { color: var(--bad); min-height: 12px; padding: 4px 0; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 240px; gap: 20px; }
  .media { min-height: 0; }
  aside { display: flex; flex-direction: column; gap: 8px; overflow-y: auto; padding: 2px; }
  dl { margin: 14px 0 0; display: grid; gap: 1px; }
  dt { color: var(--dim); font-size: 13px; }
  dd { margin: 0 0 9px; overflow-wrap: anywhere; }
</style>
