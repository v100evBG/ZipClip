<script lang="ts">
  import { ChartColumn, Clapperboard, HardDrive, Layers, Link, Settings as Gear, X } from "@lucide/svelte";
  import { app, refresh, start } from "./lib/app.svelte";
  import { batch, share } from "./lib/batch.svelte";
  import { t } from "./lib/i18n";
  import { job } from "./lib/job.svelte";
  import type { View } from "./lib/types";
  import CodecDialog from "./CodecDialog.svelte";
  import JobDialog from "./JobDialog.svelte";
  import Links from "./Links.svelte";
  import Library from "./Library.svelte";
  import Review from "./Review.svelte";
  import Settings from "./Settings.svelte";
  import ShrinkDialog from "./ShrinkDialog.svelte";
  import Space from "./Space.svelte";
  import Stats from "./Stats.svelte";
  import Viewer from "./Viewer.svelte";
  import Welcome from "./Welcome.svelte";

  start();
  const all = [
    { id: "library", icon: Clapperboard },
    { id: "review", icon: Layers },
    { id: "space", icon: HardDrive },
    { id: "stats", icon: ChartColumn },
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
          {#if id === "settings"}
            <!-- Messages live here, where they never cover anything. -->
            <div class="notes" role="status">
              {#if app.toast}
                <div class="note">
                  <button class="x" aria-label={t("close")} onclick={() => (app.toast = null)}><X size={15} /></button>
                  <span>{app.toast.text}</span>
                  {#if app.toast.action}<button class="btn" onclick={() => { const run = app.toast!.action!.run; app.toast = null; run(); }}>{app.toast.action.label}</button>{/if}
                </div>
              {/if}
              {#if !batch.open && (batch.running || batch.unseen)}
                <button class="note" onclick={() => (batch.open = true)}>
                  {#if batch.running}<span class="num">{t(batch.goal === "copies" ? "makingClips" : "shrinking", { n: batch.at + 1, total: batch.queue.length })}</span><progress max="1" value={share()}></progress>
                  {:else}<span>{t(batch.stopping ? "stopped" : "batchReady")}</span>{/if}
                </button>
              {/if}
              {#if job.running && !job.open}
                <button class="note" onclick={() => (job.open = true)}>
                  <span class="num">{t(job.phase === "upload" ? "uploading" : "makingClip")}, {Math.round(job.done * 100)}%</span>
                  <progress max="1" value={job.done}></progress>
                </button>
              {:else if job.unseen && !job.open}
                <button class="note" onclick={() => (job.open = true)}><span>{t(job.error ? "failed" : "clipReady")}</span></button>
              {/if}
            </div>
          {/if}
          <button class={{ on: app.view === id }} aria-current={app.view === id ? "page" : undefined} onclick={() => go(id)}>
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
          {#if app.view === "stats"}<Stats />{/if}
          {#if app.view === "links"}<Links />{/if}
          {#if app.view === "settings"}<Settings />{/if}
          {#if app.viewer}<Viewer />{/if}
        {/if}
      </main>
    </div>
  {/if}
{/if}

{#if app.ready}<JobDialog /><ShrinkDialog /><CodecDialog />{/if}

<style>
  .shell { height: 100%; display: grid; grid-template-columns: 192px 1fr; }
  nav { background: var(--side); padding: 12px 10px; display: flex; flex-direction: column; gap: 4px; }
  nav > button { display: flex; align-items: center; gap: 11px; min-height: 42px; padding: 0 12px; border: 0; border-radius: 8px; background: none; text-align: left; transition: background 150ms ease-out; }
  nav > button:hover { background: var(--hover); }
  nav > button.on { background: var(--accent); color: var(--on-accent); font-weight: 600; }
  .notes { margin-top: auto; display: grid; gap: 8px; padding-bottom: 6px; }
  .note { position: relative; display: grid; gap: 9px; width: 100%; padding: 11px 12px; border: 1px solid var(--accent-line); border-radius: 9px; background: var(--accent-soft); text-align: left; overflow-wrap: anywhere; animation: rise 220ms cubic-bezier(0.16, 1, 0.3, 1); }
  @keyframes rise { from { opacity: 0; transform: translateY(8px); } }
  .x { position: absolute; top: 5px; right: 5px; width: 26px; height: 26px; display: grid; place-items: center; padding: 0; border: 0; border-radius: 6px; background: none; }
  .x:hover { background: var(--hover); }
  .x + span { padding-right: 20px; }
  main { min-width: 0; min-height: 0; position: relative; overflow: hidden; }
  .page { height: 100%; }
  .row { display: flex; gap: 8px; margin-top: 6px; }
</style>
