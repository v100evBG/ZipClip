<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { CircleCheck, ExternalLink } from "@lucide/svelte";
  import { app } from "./lib/app.svelte";
  import { t } from "./lib/i18n";

  /** The pop-up lists only what is missing, Settings lists everything. */
  let { missingOnly = false }: { missingOnly?: boolean } = $props();
  const names = { h264: "H.264", hevc: "H.265 (HEVC)", av1: "AV1" } as const;
  let rows = $derived(missingOnly ? app.missingCodecs : (["h264", "hevc", "av1"] as const));
  let notes = $derived({ h264: t("h264Note"), hevc: t(app.codecs?.newest_hevc ? "hevcNew" : "hevcOld"), av1: t("av1Note") });
  const buttons = { h264: "openSettings", hevc: "openDownload", av1: "openStore" } as const;
</script>

<ul>
  {#each rows as id (id)}
    <li>
      <b>{names[id]}</b>
      {#if app.missingCodecs.includes(id)}
        <button class="btn" onclick={() => invoke("open_codec_page", { name: id })}><ExternalLink size={16} />{t(buttons[id])}</button>
        <p class="dim">{notes[id]}</p>
      {:else if app.codecs}<span class="ok"><CircleCheck size={17} />{t("installed")}</span>{/if}
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0; padding: 0; width: 100%; max-width: 460px; }
  li { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 4px 12px; padding: 10px 0; }
  li + li { border-top: 1px solid var(--line); }
  p { grid-column: 1 / -1; }
  .ok { display: flex; align-items: center; gap: 7px; color: var(--ok); }
</style>
