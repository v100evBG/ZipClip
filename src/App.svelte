<script lang="ts">
  import { Clapperboard, HardDrive, Layers, Link, Settings as Gear, X } from "@lucide/svelte";
  import { app, refresh, start } from "./lib/app.svelte";
  import { t } from "./lib/i18n";
  import type { View } from "./lib/types";
  import Links from "./Links.svelte";
  import Library from "./Library.svelte";
  import Review from "./Review.svelte";
  import Settings from "./Settings.svelte";
  import Space from "./Space.svelte";
  import Viewer from "./Viewer.svelte";
  import Welcome from "./Welcome.svelte";

  start();
  const all = [
    { id: "library", icon: Clapperboard },
    { id: "review", icon: Layers },
    { id: "space", icon: HardDrive },
    { id: "links", icon: Link },
    { id: "settings", icon: Gear },
  ] as const;
  // Shared links only take up space once there are some.
  let tabs = $derived(all.filter((tab) => tab.id !== "links" || app.links.length));
  function go(view: View) {
    app.viewer = null;
    app.view = view;
  }
</script>

{#if app.ready}
  {#if !app.settings.folder}
    <Welcome />
  {:else}
    <div class="shell">
      <nav>
        {#each tabs as { id, icon: Icon } (id)}
          <button class={{ on: app.view === id, end: id === "settings" }} aria-current={app.view === id ? "page" : undefined} onclick={() => go(id)}>
            <Icon size={19} />{t(id)}
          </button>
        {/each}
      </nav>
      <main>
        {#if app.missing && app.view !== "settings"}
          <div class="empty">
            <h1>{t("missingTitle")}</h1>
            <p class="dim">{t("missingText")}</p>
            <div class="row">
              <button class="btn primary" onclick={() => refresh()}>{t("tryAgain")}</button>
              <button class="btn" onclick={() => go("settings")}>{t("otherFolder")}</button>
            </div>
          </div>
        {:else}
          <!-- The library stays alive behind the viewer, so going back keeps the scroll position. -->
          {#if app.view === "library"}<div class="page" inert={!!app.viewer}><Library /></div>{/if}
          {#if app.view === "review"}<Review />{/if}
          {#if app.view === "space"}<Space />{/if}
          {#if app.view === "links"}<Links />{/if}
          {#if app.view === "settings"}<Settings />{/if}
          {#if app.viewer}<Viewer />{/if}
        {/if}
      </main>
    </div>
  {/if}
{/if}

<div class="toasts" role="status">
  {#if app.toast}
    <div class="toast">
      <span>{app.toast.text}</span>
      {#if app.toast.action}<button class="btn" onclick={app.toast.action.run}>{app.toast.action.label}</button>{/if}
      <button class="btn plain icon" aria-label={t("close")} onclick={() => (app.toast = null)}><X size={16} /></button>
    </div>
  {/if}
</div>

<style>
  .shell { height: 100%; display: grid; grid-template-columns: 192px 1fr; }
  nav { background: var(--side); padding: 12px 10px; display: flex; flex-direction: column; gap: 4px; }
  nav button { display: flex; align-items: center; gap: 11px; min-height: 42px; padding: 0 12px; border: 0; border-radius: 8px; background: none; text-align: left; transition: background 150ms ease-out; }
  nav button:hover { background: var(--hover); }
  nav button.on { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  nav .end { margin-top: auto; }
  main { min-width: 0; min-height: 0; position: relative; overflow: hidden; }
  .page { height: 100%; }
  .row { display: flex; gap: 8px; margin-top: 6px; }
  .toasts { position: fixed; left: 212px; bottom: 92px; z-index: 10; }
  .toast { display: flex; align-items: center; gap: 12px; padding: 9px 9px 9px 16px; border: 1px solid var(--line); border-radius: 9px; background: var(--side); box-shadow: 0 6px 20px rgb(0 0 0 / 0.22); }
</style>
