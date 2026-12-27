<script lang="ts">
  import { X } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { newerThan } from "./lib/changelog";
  import { t } from "./lib/i18n";

  let box: HTMLDialogElement;
  $effect(() => {
    if (app.changes && !box.open) box.showModal();
    if (!app.changes && box.open) box.close();
  });
  let entries = $derived(app.changes ? newerThan(app.changes.since, app.version) : []);
</script>

<dialog bind:this={box} onclose={() => (app.changes = null)} aria-labelledby="changes-title">
  <header>
    <h2 id="changes-title">{app.changes?.since ? t("updatedTo", { v: app.version }) : t("whatsNew")}</h2>
    <button class="btn plain icon" aria-label={t("close")} onclick={() => (app.changes = null)}><X size={17} /></button>
  </header>
  <div class="list">
    {#each entries as e (e.version)}
      <h3>{t("version", { v: e.version })}</h3>
      <ul>{#each app.settings.lang === "bg" ? e.bg : e.en as line (line)}<li>{line}</li>{/each}</ul>
    {/each}
  </div>
  <button class="btn primary big" onclick={() => (app.changes = null)}>{t("done")}</button>
</dialog>

<style>
  dialog { width: min(520px, calc(100vw - 40px)); max-height: calc(100vh - 60px); padding: 16px 18px 18px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg); color: var(--ink); box-shadow: 0 16px 48px rgb(0 0 0 / 0.36); }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  header { display: flex; align-items: center; gap: 9px; }
  h2 { font-size: 17px; margin-right: auto; }
  .list { min-height: 0; overflow-y: auto; }
  h3 { font-size: 14px; margin: 10px 0 4px; }
  h3:first-child { margin-top: 0; }
  ul { margin: 0; padding-left: 20px; display: grid; gap: 4px; }
  .btn { flex: none; }
</style>
