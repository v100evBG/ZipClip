<script lang="ts">
  import { startDrag } from "@crabnebula/tauri-plugin-drag";
  import { invoke } from "@tauri-apps/api/core";
  import { CircleAlert, CircleCheck, FolderOpen, GripVertical, Link } from "@lucide/svelte";
  import { toast } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { t } from "./lib/i18n";
  import { job } from "./lib/job.svelte";
  import type { Item } from "./lib/types";
  /** Progress, the finished file or link, and errors for the file on screen. */
  let { item }: { item: Item } = $props();

  function drag(e: DragEvent) {
    e.preventDefault();
    if (job.result?.path) startDrag({ item: [job.result.path], icon: item.thumb ?? job.result.path });
  }
  async function copy() {
    await invoke("copy_text", { text: job.result!.url });
    toast(t("copied"));
  }
</script>

<div role="status">
  {#if job.running}
    <div class="box">
      <p class="line"><b>{t(job.phase === "upload" ? "uploading" : "makingClip")}</b><span class="num">{Math.round(job.done * 100)}%</span></p>
      <progress max="1" value={job.done} aria-label={t(job.phase === "upload" ? "uploading" : "makingClip")}></progress>
      <button class="btn" onclick={() => invoke("cancel_job")}>{t("cancel")}</button>
    </div>
  {:else if job.id === item.id && job.error}
    <div class="box bad"><p class="line"><CircleAlert size={18} /><span>{job.error}</span></p></div>
  {:else if job.id === item.id && job.result?.url}
    <div class="box">
      <p class="line ok"><CircleCheck size={18} /><b>{t("linkCopied")}</b></p>
      <button class="btn" onclick={copy}><Link size={16} />{t("copyAgain")}</button>
    </div>
  {:else if job.id === item.id && job.result?.path}
    <div class="box">
      <p class="line ok"><CircleCheck size={18} /><b>{t("savedAs")}</b><span class="num">{size(job.result.size)}</span></p>
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="drag" draggable="true" ondragstart={drag}><GripVertical size={18} /><span>{t("dragMe")}<small>{job.result.name}</small></span></div>
      <button class="btn" onclick={() => invoke("show_made", { path: job.result!.path })}><FolderOpen size={16} />{t("showInFolder")}</button>
    </div>
  {/if}
</div>

<style>
  .box { display: grid; gap: 9px; padding: 12px; border: 1px solid var(--line); border-radius: 9px; background: var(--side); }
  .bad { border-color: var(--bad); background: var(--bad-soft); }
  .line { display: flex; align-items: flex-start; gap: 8px; }
  .line .num { margin-left: auto; }
  .ok :global(svg) { color: var(--ok); margin-top: 1px; }
  .bad :global(svg) { color: var(--bad); margin-top: 1px; }
  progress { width: 100%; height: 8px; border: 0; border-radius: 4px; overflow: hidden; appearance: none; }
  progress::-webkit-progress-bar { background: var(--hover); }
  progress::-webkit-progress-value { background: var(--accent-line); transition: width 200ms linear; }
  .drag { display: flex; align-items: center; gap: 9px; padding: 9px 10px; border: 1px dashed var(--accent-line); border-radius: 7px; background: var(--accent-soft); cursor: grab; font-weight: 600; min-width: 0; }
  .drag span { min-width: 0; }
  .drag small { display: block; font-weight: 400; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
