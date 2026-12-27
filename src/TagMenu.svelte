<script lang="ts">
  import { Check, Minus, Pencil, Plus, Tag as TagIcon } from "@lucide/svelte";
  import { tick } from "svelte";
  import { app, deleteTag, saveTag, setTag, toast } from "./lib/app.svelte";
  import { t, tagError } from "./lib/i18n";
  import type { Item, Tag } from "./lib/types";
  /** Puts tags on the given files, and makes, changes or deletes the tags themselves. */
  let { items, plain = false }: { items: Item[]; plain?: boolean } = $props();

  const colors = ["#e5484d", "#f76b15", "#ffc53d", "#46a758", "#12a594", "#0090ff", "#8e4ec6", "#e93d82", "#8b8d98"];
  let open = $state(false), box = $state<HTMLDivElement>(), nameBox = $state<HTMLInputElement>();
  /** The tag being changed. One without an id is new. */
  let edit = $state<{ id: number | null; name: string; color: string } | null>(null);
  const share = (tag: Tag) => items.filter((i) => i.tags.includes(tag.id)).length;

  async function change(tag: Tag | null) {
    // New tags start with a colour that isn't used yet.
    edit = tag ? { ...tag } : { id: null, name: "", color: colors.find((c) => !app.tags.some((g) => g.color === c)) ?? colors[0] };
    await tick();
    nameBox?.select();
  }
  function toggle() {
    open = !open;
    edit = null;
    if (open && !app.tags.length) change(null);
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    if (!edit?.name.trim()) return;
    try {
      const isNew = edit.id === null, id = await saveTag($state.snapshot(edit) as NonNullable<typeof edit>);
      if (isNew) await setTag(items.map((i) => i.id), id, true);
      edit = null;
    } catch (e) {
      toast(tagError(e));
    }
  }
  async function remove() {
    await deleteTag(edit!.id!);
    edit = null;
  }
  function away(e: PointerEvent) {
    if (open && !box?.contains(e.target as Node)) open = false;
  }
  function key(e: KeyboardEvent) {
    if (!open || e.key !== "Escape") return;
    e.stopPropagation();
    if (edit && app.tags.length) edit = null;
    else open = false;
  }
</script>

<svelte:window onpointerdowncapture={away} onkeydowncapture={key} />

<div class="box" bind:this={box}>
  <button class={["btn", { plain, on: open }]} aria-expanded={open} disabled={!items.length} onclick={toggle}><TagIcon size={16} />{t("tags")}</button>
  {#if open}
    <div class="menu">
      {#if edit}
        <form onsubmit={save}>
          <input type="text" bind:this={nameBox} bind:value={edit.name} maxlength="40" spellcheck="false" placeholder={t("tagName")} aria-label={t("tagName")} />
          <div class="colors">
            {#each colors as c (c)}<button type="button" class={["dot", { on: edit.color === c }]} style:background={c} aria-label={c} aria-pressed={edit.color === c} onclick={() => (edit!.color = c)}></button>{/each}
            <input type="color" bind:value={edit.color} aria-label={t("accentCustom")} title={t("accentCustom")} />
          </div>
          <div class="line">
            <button class="btn primary" disabled={!edit.name.trim()}>{t("save")}</button>
            {#if app.tags.length}<button type="button" class="btn" onclick={() => (edit = null)}>{t("cancel")}</button>{/if}
            {#if edit.id !== null}<button type="button" class="btn plain del" title={t("tagDeleteNote")} onclick={remove}>{t("tagDelete")}</button>{/if}
          </div>
        </form>
      {:else}
        <div class="list">
          {#each app.tags as tag (tag.id)}
            {const n = $derived(share(tag))}
            <div class="tag">
              <button class="pick" role="checkbox" aria-checked={n === items.length ? true : n ? "mixed" : false} onclick={() => setTag(items.map((i) => i.id), tag.id, n < items.length)}>
                <i style:background={tag.color}></i><span>{tag.name}</span>{#if n === items.length}<Check size={16} />{:else if n}<Minus size={16} />{/if}
              </button>
              <button class="btn plain icon" aria-label="{t('tagEdit')}: {tag.name}" title={t("tagEdit")} onclick={() => change(tag)}><Pencil size={14} /></button>
            </div>
          {/each}
        </div>
        <button class="btn plain new" onclick={() => change(null)}><Plus size={16} />{t("tagNew")}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .box { position: relative; }
  .menu { position: absolute; bottom: calc(100% + 6px); left: 0; z-index: 5; width: 262px; padding: 8px; border: 1px solid var(--line); border-radius: 10px; background: var(--bg); box-shadow: 0 8px 28px rgb(0 0 0 / 0.3); }
  .list { max-height: 260px; overflow-y: auto; }
  .tag { display: flex; align-items: center; }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; min-height: 36px; padding: 0 8px; border: 0; border-radius: 7px; background: none; text-align: left; }
  .pick:hover { background: var(--hover); }
  .pick span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pick i { flex: none; width: 14px; height: 14px; border-radius: 50%; }
  .new { width: 100%; justify-content: flex-start; padding: 0 7px; }
  form { display: grid; gap: 10px; }
  .colors { display: flex; align-items: center; justify-content: space-between; }
  .dot { width: 19px; height: 19px; padding: 0; border: 0; border-radius: 50%; }
  .dot.on { outline: 2px solid var(--ink); outline-offset: 2px; }
  input[type="color"] { width: 24px; height: 24px; padding: 0; border: 0; background: none; }
  .line { display: flex; gap: 6px; }
  .line .btn { padding: 0 10px; }
  .del { margin-left: auto; color: var(--bad); }
</style>
