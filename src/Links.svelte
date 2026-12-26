<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Copy, Trash2 } from "@lucide/svelte";
  import { app, loadLinks, toast } from "./lib/app.svelte";
  import { size } from "./lib/format";
  import { exportError, t } from "./lib/i18n";
  let busy = $state(0);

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
  <header><h1>{t("links")}</h1><p class="dim">{t("linksIntro")}</p></header>
  <ul>
    {#each app.links as l (l.id)}
      <li>
        <div><strong>{l.name}</strong><span class="dim num">{size(l.size)}, {t("expires", { date: l.date_label })}</span></div>
        <button class="btn" onclick={() => copy(l.url)}><Copy size={16} />{t("copyAgain")}</button>
        <button class="btn danger" disabled={busy === l.id} onclick={() => remove(l.id)}><Trash2 size={16} />{t("deleteUpload")}</button>
      </li>
    {:else}<li class="dim">{t("noLinks")}</li>{/each}
  </ul>
</div>

<style>
  .links { height: 100%; display: flex; flex-direction: column; padding: 16px 20px 0; }
  ul { list-style: none; margin: 12px 0 0; padding: 0 0 20px; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 8px; padding: 12px 0; border-bottom: 1px solid var(--line); }
  li div { flex: 1; min-width: 0; display: grid; }
  strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
