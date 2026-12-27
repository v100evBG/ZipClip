<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { CircleAlert, CircleCheck, ClipboardCopy, Download, FolderOpen, Link, X } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { t } from "./lib/i18n";
  import { ask, begin, job, share } from "./lib/job.svelte";
  import { filebinName, HOSTS, KEEP } from "./lib/hosts";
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
    job.stage === "ask" ? (job.kind === "replace" ? "replaceTitle" : job.kind === "link" ? "linkTitle" : job.request?.format ? "saveWhere" : "saveTitle")
    : job.stage === "running" ? (job.phase === "upload" ? "uploading" : "makingClip")
    : job.error ? "failed" : job.result?.url ? "linkCopied" : job.clipboard ? "clipboardReady" : "savedAs",
    { host: job.host },
  ));
  /** How big the upload will be. An estimate when the video still has to be made. */
  let bytes = $derived(!job.request ? 0 : job.request.summary && !job.request.summary.untouched ? job.request.summary.bytes : job.request.item.size);
  const tooBig = (limit: number | null) => limit !== null && bytes > limit;
  function submit(e: SubmitEvent) {
    e.preventDefault();
    begin();
  }
  /** The finished file in the library, once it has been read. */
  let made = $derived(job.result?.path ? app.items.find((i) => i.path === job.result!.path) : undefined);
  const link = () => ask("link", { item: made!, options: {}, trimmed: false, summary: null });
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

  {#if job.stage === "ask" && job.kind === "link"}
    <div class="hosts">
      <p class="dim">{t("uploadSize", { size: size(bytes) })}</p>
      <button class="btn host" onclick={() => share("filebin")}>
        <b>{filebinName()}</b><small>{t("noLimit")}. {t(filebinName() === "filebin.net" ? "kept7d" : "keptServer")}</small>
      </button>
      <div class="pair">
        <button class="btn host" disabled={tooBig(HOSTS.tmpfiles)} onclick={() => share("tmpfiles")}>
          <b>tmpfiles.org</b><small>{t("upTo", { n: 100 })}. {tooBig(HOSTS.tmpfiles) ? t("tooBig") : t("keptFor", { time: t(KEEP.find(([s]) => s === job.seconds)![1]) })}</small>
        </button>
        <label>{t("keepFor")}<select bind:value={job.seconds} disabled={tooBig(HOSTS.tmpfiles)}>{#each KEEP as [seconds, name] (seconds)}<option value={seconds}>{t(name)}</option>{/each}</select></label>
      </div>
      <button class="btn host" disabled={tooBig(HOSTS.uguu)} onclick={() => share("uguu")}>
        <b>uguu.me</b><small>{t("upTo", { n: 128 })}. {tooBig(HOSTS.uguu) ? t("tooBig") : t("keptFor", { time: t("keep3h") })}</small>
      </button>
      <p class="dim note">{t("uploadNote")}</p>
    </div>
  {:else if job.stage === "ask"}
    <form onsubmit={submit}>
      {#if job.kind === "replace"}
        <p>{t("replaceText")}</p>
        {#if job.request?.trimmed}<p class="warn"><CircleAlert size={18} />{t("replaceTrim")}</p>{/if}
        {#if job.request && job.request.item.audio_tracks > 1 && job.request.options.audio !== "separate"}<p class="warn"><CircleAlert size={18} />{t("replaceAudio")}</p>{/if}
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
      <p class="dim">{t("uploadNote")}</p>
    {:else if job.result?.path}
      {#if job.kind === "replace"}<p>{t(job.result.original_kept ? "originalKept" : "replaced")}</p>{/if}
      <SendBox path={job.result.path} title={t("dragMe")} note="{job.result.name}, {size(job.result.size)}" thumb={job.request?.item.thumb} />
    {/if}
    <div class="row">
      {#if job.clipboard}<button class="btn big wide" onclick={() => begin()}><Download size={17} />{t("alsoToPc")}</button>
      {:else if job.result?.url}<button class="btn big" onclick={copy}><Link size={17} />{t(copied ? "copied" : "copy")}</button>
      {:else if job.result?.path}<button class="btn big" onclick={() => invoke("show_made", { path: job.result!.path })}><FolderOpen size={17} />{t("showInFolder")}</button>
        {#if job.request?.format !== "mp3" && job.request?.format !== "ogg"}<button class="btn big" disabled={made?.status !== 1} onclick={link}><Link size={17} />{t("getLink")}</button>{/if}{/if}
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
  .hosts { display: grid; gap: 8px; }
  .btn.host { display: grid; grid-template-columns: minmax(0, 1fr); justify-content: stretch; justify-items: start; align-content: center; gap: 1px; padding: 8px 12px; text-align: left; white-space: normal; overflow-wrap: anywhere; }
  .host small { font-size: 13px; color: var(--dim); }
  .pair { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 8px; }
  .pair label { font-weight: 400; font-size: 13px; align-content: center; gap: 3px; }
  .hosts .note { margin-top: 4px; }
  .link { user-select: text; -webkit-user-select: text; overflow-wrap: anywhere; padding: 9px 11px; margin-bottom: 8px; border-radius: 7px; background: var(--side); }
  .progress { display: flex; align-items: center; gap: 12px; }
  .progress b { min-width: 40px; text-align: right; }
</style>
