<script lang="ts">
  import { CircleAlert, Image, Film } from "@lucide/svelte";
  import type { Snippet } from "svelte";
  import { src } from "./lib/app.svelte";
  import { clock } from "./lib/format";
  import { t } from "./lib/i18n";
  import type { Item } from "./lib/types";
  let { item, children }: { item: Item; children?: Snippet } = $props();
</script>

<span class="thumb">
  {#if item.thumb}
    <img src={src(item.thumb, item)} alt="" loading="lazy" decoding="async" draggable="false" />
  {:else if item.status === 2}
    <span class="bad"><CircleAlert size={18} />{t("unreadable")}</span>
  {:else if item.kind === "image"}<Image size={22} />{:else}<Film size={22} />{/if}
  {#if item.duration > 0}<span class="len num">{clock(item.duration)}</span>{/if}
  {@render children?.()}
</span>

<style>
  .thumb { width: 100%; }
  .len { position: absolute; right: 6px; bottom: 6px; background: rgb(0 0 0 / 0.78); color: #fff; border-radius: 4px; padding: 1px 6px; font-size: 12px; }
  .bad { display: flex; gap: 6px; align-items: center; font-size: 12px; }
</style>
