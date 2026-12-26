<script lang="ts">
  import { startDrag } from "@crabnebula/tauri-plugin-drag";
  import { invoke } from "@tauri-apps/api/core";
  import { Check, Copy, GripVertical } from "@lucide/svelte";
  import { toast } from "./lib/app.svelte";
  import { t } from "./lib/i18n";
  /** A file that can be dragged into a chat, or copied and pasted there. */
  let { path, title, note, thumb = null }: { path: string; title: string; note: string; thumb?: string | null } = $props();
  let copied = $state(false);

  function drag(e: DragEvent) {
    e.preventDefault();
    startDrag({ item: [path], icon: thumb ?? path, mode: "copy" });
  }
  async function copy() {
    try {
      await invoke("copy_file", { path });
      copied = true;
      setTimeout(() => (copied = false), 1800);
    } catch {
      toast(t("fileBusy"));
    }
  }
</script>

<div class="send">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="drag" draggable="true" ondragstart={drag}><GripVertical size={18} /><span>{title}<small>{note}</small></span></div>
  <button class="btn icon" onclick={copy} aria-label={t(copied ? "fileCopied" : "copyFile")} title={t("copyFile")}>{#if copied}<Check size={17} />{:else}<Copy size={17} />{/if}</button>
</div>

<style>
  .send { display: flex; gap: 6px; }
  .drag { flex: 1; min-width: 0; display: flex; align-items: center; gap: 9px; padding: 8px 10px; border: 1px dashed var(--accent-line); border-radius: 7px; background: var(--accent-soft); cursor: grab; font-weight: 600; }
  .drag span { min-width: 0; }
  small { display: block; font-weight: 400; font-size: 13px; overflow-wrap: anywhere; }
  .btn { height: auto; }
</style>
