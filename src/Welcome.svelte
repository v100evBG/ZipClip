<script lang="ts">
  import { FolderOpen } from "@lucide/svelte";
  import { app, saveSettings } from "./lib/app.svelte";
  import { pickFolder } from "./lib/folder";
  import { t } from "./lib/i18n";
  let found = $derived([app.suggested, app.moments].filter((f) => f !== null));
</script>

<div class="empty">
  <FolderOpen size={44} strokeWidth={1.4} />
  <h1>{t("welcome")}</h1>
  {#if found.length}
    <p class="dim">{t("welcomeFound")}</p>
    {#each found as folder (folder)}<p class="path">{folder}</p>{/each}
    <button class="btn primary big" onclick={() => saveSettings({ folder: found[0], more_folders: found.slice(1) })}>{t(found.length > 1 ? "useFolders" : "useFolder")}</button>
    <button class="btn plain" onclick={pickFolder}>{t("otherFolder")}</button>
  {:else}
    <p class="dim">{t("welcomeNone")}</p>
    <button class="btn primary big" onclick={pickFolder}>{t("chooseFolder")}</button>
  {/if}
  <select aria-label={t("language")} value={app.settings.lang} onchange={(e) => saveSettings({ lang: e.currentTarget.value as "en" | "bg" })}>
    <option value="en">English</option>
    <option value="bg">Български</option>
  </select>
</div>

<style>
  .path { font-weight: 600; overflow-wrap: anywhere; margin-bottom: 8px; }
  select { margin-top: 20px; }
</style>
