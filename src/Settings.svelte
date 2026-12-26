<script lang="ts">
  import { Check } from "@lucide/svelte";
  import { app, saveSettings } from "./lib/app.svelte";
  import { pickFolder } from "./lib/folder";
  import { t } from "./lib/i18n";
  import type { Settings } from "./lib/types";

  const colors = ["#c42b1c", "#d9730d", "#ffc52e", "#1e8a4c", "#0f7f8c", "#0067c0", "#7a4fd0", "#c2388a"];
  let custom = $derived(app.settings.accent && !colors.includes(app.settings.accent) ? app.settings.accent : null);
</script>

<div class="settings">
  <h1>{t("settings")}</h1>
  <div class="row">
    <h2>{t("folder")}</h2>
    <div class="line"><span class="path">{app.settings.folder}</span><button class="btn" onclick={pickFolder}>{t("change")}</button></div>
  </div>
  <div class="row">
    <h2>{t("language")}</h2>
    <div><select aria-label={t("language")} value={app.settings.lang} onchange={(e) => saveSettings({ lang: e.currentTarget.value as Settings["lang"] })}><option value="en">English</option><option value="bg">Български</option></select></div>
  </div>
  <div class="row">
    <h2>{t("appearance")}</h2>
    <div class="line">
      {#each [["system", "tSystem"], ["light", "tLight"], ["dark", "tDark"]] as const as [value, label] (value)}
        <button class={["btn", { on: app.settings.theme === value }]} aria-pressed={app.settings.theme === value} onclick={() => saveSettings({ theme: value })}>{t(label)}</button>
      {/each}
    </div>
  </div>
  <div class="row">
    <h2>{t("accentColor")}</h2>
    <div class="line">
      <button class={["btn", { on: !app.settings.accent }]} aria-pressed={!app.settings.accent} onclick={() => saveSettings({ accent: null })}><i style:background={app.windowsAccent}></i>{t("accentWindows")}</button>
      {#each colors as c (c)}
        <button class="swatch" style:background={c} aria-label={c} aria-pressed={app.settings.accent === c} onclick={() => saveSettings({ accent: c })}>
          {#if app.settings.accent === c}<span><Check size={15} strokeWidth={3} /></span>{/if}
        </button>
      {/each}
      <label class={["btn", { on: custom }]}><input type="color" value={custom ?? app.settings.accent ?? app.windowsAccent} onchange={(e) => saveSettings({ accent: e.currentTarget.value })} />{t("accentCustom")}</label>
    </div>
  </div>
</div>

<style>
  .settings { height: 100%; overflow-y: auto; padding: 16px 20px; }
  h1 { margin-bottom: 8px; }
  .row { display: grid; grid-template-columns: 180px minmax(0, 1fr); gap: 16px; align-items: center; padding: 16px 0; border-bottom: 1px solid var(--line); max-width: 860px; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .path { overflow-wrap: anywhere; margin-right: 6px; }
  i { width: 16px; height: 16px; border-radius: 4px; border: 1px solid var(--ctl-line); }
  .swatch { width: 36px; height: 36px; border-radius: 7px; border: 1px solid var(--ctl-line); display: grid; place-items: center; padding: 0; }
  .swatch span { background: #fff; color: #16191d; border-radius: 50%; width: 22px; height: 22px; display: grid; place-items: center; }
  input[type="color"] { width: 20px; height: 20px; padding: 0; border: 0; background: none; }
</style>
