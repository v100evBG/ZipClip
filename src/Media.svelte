<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { batch } from "./lib/batch.svelte";
  import { src } from "./lib/app.svelte";
  import { t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  import Player from "./Player.svelte";
  import Zoom from "./Zoom.svelte";
  let { item, autoplay = false, review = false, loop = false, zoomed = $bindable(false), arrows = false, mini = false }:
    { item: Item; autoplay?: boolean; review?: boolean; loop?: boolean; zoomed?: boolean; arrows?: boolean; mini?: boolean } = $props();
  let failed = $state(false);
</script>

<!-- A file can't be replaced while it is open. -->
{#if batch.current === item.id}
  <div class="pic"><p class="msg">{t("shrinkingThis")}</p></div>
{:else if item.kind === "video"}
  <Player {item} {autoplay} {review} {loop} {arrows} {mini} bind:zoomed />
{:else}
  <div class="pic">
    {#await invoke<string>("viewable_image", { id: item.id })}<p class="msg">{t("converting")}</p>{:then path}
      {#if failed}<p class="msg">{t("imageFailed")}</p>
      {:else}<Zoom bind:zoomed><img src={src(path, item)} alt={item.name} draggable="false" onerror={() => (failed = true)} /></Zoom>{/if}
    {:catch}<p class="msg">{t("imageFailed")}</p>{/await}
  </div>
{/if}

<style>
  .pic { width: 100%; height: 100%; min-height: 0; background: #0b0c0e; border-radius: 9px; overflow: hidden; }
  img { width: 100%; height: 100%; object-fit: contain; display: block; }
  .msg { color: #fff; padding: 20px; text-align: center; margin: auto; }
</style>
