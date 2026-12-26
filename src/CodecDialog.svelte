<script lang="ts">
  import { app, saveSettings } from "./lib/app.svelte";
  import { t } from "./lib/i18n";
  import Codecs from "./Codecs.svelte";

  // Shown once, after the folder is chosen, and only when something is missing.
  let box: HTMLDialogElement;
  let missing = $derived(app.missingCodecs.length > 0);
  $effect(() => {
    if (!app.settings.folder || !app.codecs || app.settings.codecs_checked || box.open) return;
    if (missing) box.showModal();
    else saveSettings({ codecs_checked: true });
  });
</script>

<dialog bind:this={box} onclose={() => saveSettings({ codecs_checked: true })} aria-labelledby="codec-title">
  <h2 id="codec-title">{t(missing ? "codecTitle" : "codecReady")}</h2>
  <p class="dim">{t(missing ? "codecText" : "codecRestart")}</p>
  <Codecs missingOnly />
  <button class={["btn big", { primary: !missing }]} onclick={() => box.close()}>{t(missing ? "skip" : "done")}</button>
</dialog>

<style>
  dialog { width: min(480px, calc(100vw - 40px)); padding: 18px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg); color: var(--ink); box-shadow: 0 16px 48px rgb(0 0 0 / 0.36); }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  h2 { font-size: 17px; margin-bottom: 6px; }
  .btn { width: 100%; margin-top: 8px; }
</style>
