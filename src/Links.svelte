<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Copy, Download, LoaderCircle, Play, Trash2 } from "@lucide/svelte";
  import { app, loadLinks, toast } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { exportError, t } from "./lib/i18n";
  let busy = $state(0), history = $state(false), loading = $state.raw(new Set<number>());
  let active = $derived(app.links.filter((l) => l.state === "active"));
  let ended = $derived(app.links.filter((l) => l.state !== "active"));
  let shown = $derived(history ? ended : active);
  loadLinks(); // Some may have expired since the last look.

  async function copy(url: string) {
    await invoke("copy_text", { text: url });
    toast(t("copied"));
  }
  const open = (id: number) => invoke("open_link", { id }).catch((e) => toast(exportError(e)));
  async function download(id: number) {
    loading = new Set(loading).add(id);
    try {
      const path = await invoke<string>("download_link", { id });
      toast(t("downloaded"), { label: t("showInFolder"), run: () => invoke("show_made", { path }) });
    } catch (e) {
      toast(exportError(e, { host: "" }));
    }
    const left = new Set(loading);
    left.delete(id);
    loading = left;
  }
  const host = (url: string) => new URL(url).host.replace(/^d\./, "");
  async function remove(id: number, url: string) {
    busy = id;
    try {
      await invoke("delete_link", { id });
      toast(t("uploadDeleted"));
    } catch (e) {
      toast(exportError(e, { host: host(url) }));
    }
    busy = 0;
    loadLinks();
  }
</script>

<div class="links">
  <header><h1>{t("links")}</h1><p class="dim">{t(history ? "linksHistory" : "linksIntro")}</p></header>
  <div class="tabs">
    <button class={["btn", { on: !history }]} aria-pressed={!history} onclick={() => (history = false)}>{t("linksActive")} <span class="num">{active.length}</span></button>
    <button class={["btn", { on: history }]} aria-pressed={history} onclick={() => (history = true)}>{t("linksExpired")} <span class="num">{ended.length}</span></button>
  </div>
  <ul>
    {#each shown as l (l.id)}
      <li>
        <div><strong>{l.name}</strong><span class="dim num">{host(l.url)}, {size(l.size)}{l.shared_label ? `, ${t("sharedOn", { date: l.shared_label })}` : ""}, {l.state === "active" ? t("expires", { date: l.date_label }) : l.state === "deleted" ? t("linkDeleted") : t("linkExpired", { date: l.date_label })}</span></div>
        {#if l.state === "active"}
          <button class="btn icon" aria-label={t("copy")} title={t("copy")} onclick={() => copy(l.url)}><Copy size={17} /></button>
          <button class="btn icon" aria-label={t("openLink")} title={t("openLink")} onclick={() => open(l.id)}><Play size={17} /></button>
          <button class={["btn icon", { spin: loading.has(l.id) }]} disabled={loading.has(l.id)} aria-label={t(loading.has(l.id) ? "downloading" : "download")} title={t(loading.has(l.id) ? "downloading" : "download")} onclick={() => download(l.id)}>
            {#if loading.has(l.id)}<LoaderCircle size={17} />{:else}<Download size={17} />{/if}
          </button>
          {#if l.service === "filebin"}<button class="btn icon danger" disabled={busy === l.id} aria-label={t("deleteUpload")} title={t("deleteUpload")} onclick={() => remove(l.id, l.url)}><Trash2 size={17} /></button>{/if}
        {/if}
      </li>
    {:else}<li class="dim">{t(history ? "linksNever" : "noLinks")}</li>{/each}
  </ul>
</div>

<style>
  .links { height: 100%; display: flex; flex-direction: column; padding: 16px 20px 0; }
  .tabs { display: flex; gap: 8px; margin-top: 14px; }
  ul { list-style: none; margin: 8px 0 0; padding: 0 0 20px; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 8px; min-height: 61px; padding: 12px 0; border-bottom: 1px solid var(--line); }
  li div { flex: 1; min-width: 0; display: grid; }
  .spin :global(svg) { animation: spin 900ms linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
