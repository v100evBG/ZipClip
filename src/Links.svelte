<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Copy, Trash2 } from "@lucide/svelte";
  import { app, loadLinks, toast } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { exportError, t } from "./lib/i18n";
  let busy = $state(0), history = $state(false);
  let active = $derived(app.links.filter((l) => l.state === "active"));
  let shown = $derived(history ? app.links : active);
  loadLinks(); // Some may have expired since the last look.

  async function copy(url: string) {
    await invoke("copy_text", { text: url });
    toast(t("copied"));
  }
  async function remove(id: number) {
    busy = id;
    try {
      await invoke("delete_link", { id });
      toast(t("uploadDeleted"));
    } catch (e) {
      toast(exportError(e));
    }
    busy = 0;
    loadLinks();
  }
</script>

<div class="links">
  <header><h1>{t("links")}</h1><p class="dim">{t(history ? "linksHistory" : "linksIntro")}</p></header>
  <div class="tabs">
    <button class={["btn", { on: !history }]} aria-pressed={!history} onclick={() => (history = false)}>{t("linksActive")} <span class="num">{active.length}</span></button>
    <button class={["btn", { on: history }]} aria-pressed={history} onclick={() => (history = true)}>{t("linksExpired")} <span class="num">{app.links.length}</span></button>
  </div>
  <ul>
    {#each shown as l (l.id)}
      <li>
        <div><strong>{l.name}</strong><span class="dim num">{size(l.size)}{l.shared_label ? `, ${t("sharedOn", { date: l.shared_label })}` : ""}, {l.state === "active" ? t("expires", { date: l.date_label }) : l.state === "deleted" ? t("linkDeleted") : t("linkExpired", { date: l.date_label })}</span></div>
        {#if l.state === "active"}
          <button class="btn" onclick={() => copy(l.url)}><Copy size={16} />{t("copyAgain")}</button>
          <button class="btn danger" disabled={busy === l.id} onclick={() => remove(l.id)}><Trash2 size={16} />{t("deleteUpload")}</button>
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
  strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
