<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Check, Plus, RefreshCw, ScrollText, X } from "@lucide/svelte";
  import Codecs from "./Codecs.svelte";
  import { app, installUpdate, saveSettings, toast } from "./lib/app.svelte";
  import { addFolder, clipsFolder, pickClipsFolder, pickFolder } from "./lib/folder";
  import { batch } from "./lib/batch.svelte";
  import { job } from "./lib/job.svelte";
  import { t, updateError } from "./lib/i18n";
  import { DISCORD, type Settings } from "./lib/types";

  const colors = ["#c42b1c", "#d9730d", "#ffc52e", "#1e8a4c", "#0f7f8c", "#0067c0", "#7a4fd0", "#c2388a"];
  let custom = $derived(app.settings.accent && !colors.includes(app.settings.accent) ? app.settings.accent : null);

  /** Already in the library, on its own or as part of a bigger folder. */
  const known = (folder: string) => [app.settings.folder, ...app.settings.more_folders].some((f) => f && `${folder}\\`.toLowerCase().startsWith(`${f}\\`.toLowerCase()));
  /** Saves a typed address, or puts the old one back and says what is wrong. */
  async function saveTyped(input: HTMLInputElement, name: "update_repo" | "filebin_url") {
    try {
      await saveSettings({ [name]: input.value.trim() });
      if (name === "update_repo") [answer, found] = ["", null];
    } catch (e) {
      input.value = app.settings[name];
      toast(t(String(e) === "bad-repo" ? "eRepo" : "eServer"));
    }
  }
  let checking = $state(false), answer = $state(""), found = $state<string | null>(null), key = $state("");
  async function check() {
    [checking, answer, found] = [true, "", null];
    try {
      found = await invoke<string | null>("check_updates");
      if (!found) answer = t("upToDate");
    } catch (e) {
      answer = updateError(e);
    }
    checking = false;
  }
  async function saveKey(value: string) {
    try {
      await invoke("set_update_key", { key: value });
      app.updateKey = !!value.trim();
      key = "";
      toast(t(value ? "keyStored" : "keyRemoved"));
    } catch {
      toast(t("keyFailed"));
    }
  }
</script>

<div class="settings">
  <h1>{t("settings")}</h1>
  <div class="row">
    <h2>{t("folder")}</h2>
    <div class="line"><span class="path">{app.settings.folder}</span><button class="btn" onclick={pickFolder}>{t("change")}</button>
      {#each app.settings.more_folders as folder (folder)}
        <i class="break"></i><span class="path">{folder}</span><button class="btn plain icon" aria-label="{t('folderRemove')}: {folder}" title="{t('folderRemove')}. {t('folderRemoveNote')}" onclick={() => saveSettings({ more_folders: app.settings.more_folders.filter((f) => f !== folder) })}><X size={16} /></button>
      {/each}
      <i class="break"></i>
      {#if app.moments && !known(app.moments)}<button class="btn" title={app.moments} onclick={() => addFolder(app.moments!)}><Plus size={16} />{t("folderMoments")}</button>{/if}
      <button class="btn" onclick={() => addFolder()}><Plus size={16} />{t("folderAdd")}</button>
    </div>
  </div>
  <div class="row">
    <h2>{t("clipsFolder")}</h2>
    <div class="line"><span class="path">{clipsFolder()}</span><button class="btn" onclick={pickClipsFolder}>{t("change")}</button>
      {#if app.settings.clips_folder}<p class="dim">{t("clipsFolderNote")}</p>{/if}</div>
  </div>
  <div class="row">
    <h2>{t("discordAccount")}</h2>
    <div class="line">
      {#each [["free", "dFree"], ["basic", "dBasic"], ["nitro", "dNitro"]] as const as [value, label] (value)}
        <button class={["btn", { on: app.settings.discord === value }]} aria-pressed={app.settings.discord === value} onclick={() => saveSettings({ discord: value })}>{t(label, { n: DISCORD[value] })}</button>
      {/each}
    </div>
  </div>
  <div class="row">
    <h2>{t("uploadServer")}</h2>
    <div class="stack">
      <input type="text" class="wide" placeholder="https://filebin.net" spellcheck="false" aria-label={t("uploadServer")} value={app.settings.filebin_url} onchange={(e) => saveTyped(e.currentTarget, "filebin_url")} />
      <p class="dim">{t("uploadServerNote")}</p>
    </div>
  </div>
  <div class="row">
    <h2>{t("playback")}</h2>
    <label class="check"><input type="checkbox" checked={app.settings.autoplay} onchange={(e) => saveSettings({ autoplay: e.currentTarget.checked })} />{t("autoplay")}</label>
  </div>
  <div class="row">
    <h2>{t("surprise")}</h2>
    <div class="line">
      {#each [["all", "surpriseAll"], ["favorites", "favorites"], ["clips", "sourceClips"]] as const as [value, label] (value)}
        <button class={["btn", { on: app.settings.surprise === value }]} aria-pressed={app.settings.surprise === value} onclick={() => saveSettings({ surprise: value })}>{t(label)}</button>
      {/each}
    </div>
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
  <div class="row">
    <h2>{t("codecs")}</h2>
    <Codecs />
  </div>
  <div class="row">
    <h2>{t("updates")}</h2>
    <div class="stack">
      <div class="line"><span class="num">{t("version", { v: app.version })}</span><button class="btn" disabled={checking} onclick={check}><RefreshCw size={16} />{t(checking ? "checking" : "checkNow")}</button></div>
      {#if found}<div class="line"><b>{t("updateFound", { v: found })}</b><button class="btn primary" disabled={job.running || batch.running} onclick={installUpdate}>{t("updateNow")}</button></div>
      {:else if answer}<p role="status">{answer}</p>{/if}
      <label class="check"><input type="checkbox" checked={app.settings.check_updates} onchange={(e) => saveSettings({ check_updates: e.currentTarget.checked })} />{t("autoCheck")}</label>
      <button class="btn" onclick={() => (app.changes = { since: null })}><ScrollText size={16} />{t("whatsNew")}</button>
      <label>{t("updateRepo")}<input type="text" placeholder="v100evBG/ZipClip" spellcheck="false" value={app.settings.update_repo} onchange={(e) => saveTyped(e.currentTarget, "update_repo")} /></label>
      <p class="dim">{t("updateRepoNote")}</p>
      <details>
        <summary>{t("privateRepo")}</summary>
        <div class="stack">
          <p class="dim">{t("privateNote")}</p>
          <label>{t("key")}<input type="password" autocomplete="off" placeholder={app.updateKey ? t("keySaved") : ""} bind:value={key} /></label>
          <div class="line"><button class="btn" disabled={!key.trim()} onclick={() => saveKey(key)}>{t("saveKey")}</button>{#if app.updateKey}<button class="btn" onclick={() => saveKey("")}>{t("removeKey")}</button>{/if}</div>
        </div>
      </details>
    </div>
  </div>
</div>

<style>
  .settings { height: 100%; overflow-y: auto; padding: 16px 20px; }
  h1 { margin-bottom: 8px; }
  .row { display: grid; grid-template-columns: 180px minmax(0, 1fr); gap: 16px; align-items: center; padding: 16px 0; border-bottom: 1px solid var(--line); max-width: 860px; }
  .line { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .row:has(.stack) > h2 { align-self: start; padding-top: 8px; }
  .stack { display: grid; gap: 12px; justify-items: start; }
  .stack .stack { padding-top: 10px; }
  .stack label:not(.check) { display: grid; gap: 4px; width: 340px; font-size: 13px; }
  .wide { width: 340px; }
  .check { display: flex; align-items: center; gap: 10px; min-height: 28px; }
  .check input { width: 18px; height: 18px; margin: 0; }
  .break { flex-basis: 100%; width: 0; height: 0; border: 0; }
  .path { overflow-wrap: anywhere; margin-right: 6px; }
  i { width: 16px; height: 16px; border-radius: 4px; border: 1px solid var(--ctl-line); }
  .swatch { width: 36px; height: 36px; border-radius: 7px; border: 1px solid var(--ctl-line); display: grid; place-items: center; padding: 0; }
  .swatch span { background: #fff; color: #16191d; border-radius: 50%; width: 22px; height: 22px; display: grid; place-items: center; }
  input[type="color"] { width: 20px; height: 20px; padding: 0; border: 0; background: none; }
</style>
