<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import { replace, toast } from "./lib/app.svelte";
  import { label } from "./lib/format";
  import { errorText, t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  /** A file name that turns into a text box when clicked. Enter or clicking elsewhere renames the file, Escape leaves it. */
  let { item, full = false, onbusy, onpick }: {
    item: Item;
    /** Shows the whole file name instead of leaving out the date ShadowPlay adds. */
    full?: boolean;
    /** Told when the file has to be closed, because Windows can't rename an open one. */
    onbusy?: (busy: boolean) => void;
    /** Gets the click first, and returns true when it meant something else. */
    onpick?: (e: MouseEvent) => boolean;
  } = $props();

  let editing = $state(false), text = $state(""), saving = false;
  let shown = $derived(full ? item.name : label(item));
  function begin(e: MouseEvent) {
    if (onpick?.(e)) return;
    text = shown;
    editing = true;
  }
  async function save(stay: boolean) {
    if (!editing || saving) return;
    const wanted = text.trim(), { id } = item;
    if (!wanted || wanted === shown || wanted === item.name) return void (editing = false);
    saving = true;
    onbusy?.(true);
    await tick();
    try {
      replace(await invoke<Item>("rename_item", { id, name: wanted }));
      editing = false;
    } catch (e) {
      toast(errorText(e));
      if (!stay) editing = false;
    }
    onbusy?.(false);
    saving = false;
  }
  function key(e: KeyboardEvent) {
    e.stopPropagation();
    if (e.key === "Enter") save(true);
    if (e.key === "Escape") editing = false;
  }
</script>

{#if editing}
  <!-- svelte-ignore a11y_autofocus -->
  <input type="text" bind:value={text} autofocus onfocus={(e) => e.currentTarget.select()} onblur={() => save(false)} onkeydown={key} maxlength="150" spellcheck="false" aria-label={t("newName")} />{#if full}<span>.{item.ext}</span>{/if}
{:else}
  <button class="name" title="{item.name}.{item.ext}&#10;{t('editName')}" onclick={begin}>{shown}{full ? `.${item.ext}` : ""}</button>
{/if}

<style>
  .name { display: block; min-width: 0; max-width: 100%; height: 26px; padding: 0 5px; margin-left: -5px; border: 0; border-radius: 5px; background: none; font-weight: 600; text-align: left; cursor: text; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name:hover { background: var(--hover); }
  input { width: 100%; height: 26px; min-height: 0; margin-left: -5px; padding: 0 4px; font-weight: 600; }
</style>
