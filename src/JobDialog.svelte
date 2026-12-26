<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { CircleAlert, CircleCheck, ClipboardCopy, Download, FolderOpen, Link, X } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { t } from "./lib/i18n";
  import { ask, begin, job } from "./lib/job.svelte";
  import SendBox from "./SendBox.svelte";

  let box: HTMLDialogElement, copied = $state(false);
  $effect(() => {
    if (job.open) job.unseen = false;
    if (job.open && !box.open) box.showModal();
    if (!job.open && box.open) box.close();
  });
  const words = { lossless: "qLossless", good: "qGood", soft: "qSoft", poor: "qPoor" } as const;
  let q = $derived(job.request?.summary);
  let title = $derived(t(
    job.stage === "ask" ? (job.kind === "replace" ? "replaceTitle" : job.request?.format ? "saveWhere" : "saveTitle")
    : job.stage === "running" ? (job.phase === "upload" ? "uploading" : "makingClip")
    : job.error ? "failed" : job.result?.url ? "linkCopied" : job.clipboard ? "clipboardReady" : "savedAs",
  ));
  function submit(e: SubmitEvent) {
    e.preventDefault();
    begin();
  }
  /** The finished file in the library, once it has been read. */
  let made = $derived(job.result?.path ? app.items.find((i) => i.path === job.result!.path) : undefined);
  const share = () => ask("link", { item: made!, options: {}, trimmed: false, summary: null });
  /** A new clip opens right away. A saved frame doesn't, so more can be taken from the same video. */
  function finish() {
    job.open = false;
    if (!made || made.kind !== "video" || made.id === app.viewer?.id) return;
    const ids = (app.viewer?.ids ?? []).filter((i) => i !== made!.id);
    ids.splice(ids.indexOf(app.viewer?.id ?? -1) + 1, 0, made.id);
    app.viewer = { ids, id: made.id };
  }
  async function copy() {
    await invoke("copy_text", { text: job.result!.url });
    copied = true;
    setTimeout(() => (copied = false), 1800);
  }
</script>

<!-- Closing while it works only hides it: the progress stays in the sidebar. -->
<dialog bind:this={box} onclose={() => (job.open = false)} aria-labelledby="job-title">
  <header>
    {#if job.stage === "done"}<span class={job.error ? "bad" : "ok"}>{#if job.error}<CircleAlert size={21} />{:else}<CircleCheck size={21} />{/if}</span>{/if}
    <h2 id="job-title">{title}</h2>
    <button class="btn plain icon" aria-label={t("close")} onclick={() => (job.open = false)}><X size={17} /></button>
  </header>

  {#if job.stage === "ask"}
    <form onsubmit={submit}>
      {#if job.kind === "replace"}
        <p>{t("replaceText")}</p>
        {#if job.request?.trimmed}<p class="warn"><CircleAlert size={18} />{t("replaceTrim")}</p>{/if}
        {#if q && q.quality !== "lossless"}<p class="warn"><CircleAlert size={18} />{t("replaceQuality", { h: q.height, fps: q.fps })}</p>{/if}
      {:else}
        <!-- svelte-ignore a11y_autofocus -->
        <label>{t("clipName")}<input type="text" bind:value={job.name} autofocus onfocus={(e) => e.currentTarget.select()} maxlength="150" spellcheck="false" aria-invalid={!!job.error} aria-describedby="job-error" /></label>
        {#if q}<p class="dim">{t(words[q.quality], { h: q.height, fps: q.fps })}</p>{/if}
      {/if}
      <p class="bad" id="job-error" role="alert">{job.error}</p>
      <div class="row">
        {#if job.kind === "replace"}
          <button type="button" class="btn big" onclick={() => (job.open = false)}>{t("cancel")}</button>
          <button class="btn primary big">{t("replaceGo")}</button>
        {:else}
          <button type="button" class="btn big" onclick={() => begin(true)}><ClipboardCopy size={17} />{t("toClipboard")}</button>
          <button class="btn primary big"><Download size={17} />{t("toPc")}</button>
        {/if}
      </div>
      {#if job.kind !== "replace"}<p class="dim note">{t("clipboardNote")}</p>{/if}
    </form>
  {:else if job.stage === "running"}
    <div class="progress"><progress max="1" value={job.done} aria-label={title}></progress><b class="num">{Math.round(job.done * 100)}%</b></div>
    <div class="row">
      <button class="btn big" onclick={() => invoke("cancel_job")}>{t("cancel")}</button>
      <button class="btn big" onclick={() => (job.open = false)}>{t("hide")}</button>
    </div>
  {:else}
    {#if job.error}<p>{job.error}</p>
    {:else if job.result?.url}
      <p class="link">{job.result.url}</p>
      <p class="dim">{t("linkNote")}</p>
    {:else if job.result?.path}
      {#if job.kind === "replace"}<p>{t(job.result.original_kept ? "originalKept" : "replaced")}</p>{/if}
      <SendBox path={job.result.path} title={t("dragMe")} note="{job.result.name}, {size(job.result.size)}" thumb={job.request?.item.thumb} />
    {/if}
    <div class="row">
      {#if job.clipboard}<button class="btn big wide" onclick={() => begin()}><Download size={17} />{t("alsoToPc")}</button>
      {:else if job.result?.url}<button class="btn big" onclick={copy}><Link size={17} />{t(copied ? "copied" : "copyAgain")}</button>
      {:else if job.result?.path}<button class="btn big" onclick={() => invoke("show_made", { path: job.result!.path })}><FolderOpen size={17} />{t("showInFolder")}</button>
        {#if job.request?.format !== "mp3" && job.request?.format !== "ogg"}<button class="btn big" disabled={made?.status !== 1} onclick={share}><Link size={17} />{t("getLink")}</button>{/if}{/if}
      <button class={["btn primary big", { wide: job.result?.path }]} onclick={finish}>{t("done")}</button>
    </div>
    {#if job.result?.path && (job.clipboard || (job.request?.format !== "mp3" && job.request?.format !== "ogg"))}<p class="dim note">{t(job.clipboard ? "clipboardNote" : "linkNote")}</p>{/if}
  {/if}
</dialog>

<style>
  dialog { width: min(460px, calc(100vw - 40px)); padding: 16px 18px 18px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg); color: var(--ink); box-shadow: 0 16px 48px rgb(0 0 0 / 0.36); }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  dialog[open] { animation: pop 180ms cubic-bezier(0.16, 1, 0.3, 1); }
  @keyframes pop { from { opacity: 0; transform: translateY(8px); } }
  header { display: flex; align-items: center; gap: 9px; margin-bottom: 12px; }
  h2 { font-size: 17px; margin-right: auto; }
  header span { display: grid; }
  form, label { display: grid; gap: 10px; }
  label { gap: 5px; font-weight: 600; }
  label input { font-weight: 400; min-height: 40px; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 14px; }
  .btn.big { padding: 0 10px; }
  .wide { grid-column: 1 / -1; order: 1; }
  .note { margin-top: 10px; font-size: 13px; }
  .ok, .ok :global(svg) { color: var(--ok); }
  .bad { color: var(--bad); }
  .bad:empty { display: none; }
  .warn { display: flex; gap: 9px; padding: 10px 12px; border-radius: 8px; background: var(--bad-soft); }
  .warn :global(svg) { color: var(--bad); margin-top: 1px; }
  .link { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; padding: 9px 11px; margin-bottom: 8px; border-radius: 7px; background: var(--side); }
  .progress { display: flex; align-items: center; gap: 12px; }
  .progress b { min-width: 40px; text-align: right; }
</style>
