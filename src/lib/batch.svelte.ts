import { invoke } from "@tauri-apps/api/core";
import { app, refresh } from "./app.svelte";
import { label } from "./format";
import { exportError } from "./i18n";
import { job } from "./job.svelte";
import type { Done, Item } from "./types";

/** Many videos made smaller one after another: in place, or as copies for sending. */
class Batch {
  open = $state(false);
  stage = $state<"ask" | "running" | "done">("ask");
  goal = $state<"shrink" | "copies">("shrink");
  /** Videos picked by hand. Empty when they are chosen by age in the pop-up. */
  picked = $state.raw<number[]>([]);
  queue = $state.raw<number[]>([]);
  at = $state(0);
  /** The video being replaced, which nothing else may have open. */
  current = $state<number | null>(null);
  saved = $state(0);
  finished = $state(0);
  skipped = $state(0);
  failed = $state.raw<string[]>([]);
  stopping = $state(false);
  /** It finished while the pop-up was hidden. */
  unseen = $state(false);
  running = $derived(this.stage === "running");
}
export const batch = new Batch();

export function openBatch(picked: number[]) {
  if (!batch.running) Object.assign(batch, { stage: "ask", picked, goal: "shrink", unseen: false });
  batch.open = true;
}
/** How much of everything is done, from 0 to 1. */
export const share = () => Math.min(1, (batch.at + job.done) / Math.max(1, batch.queue.length));

export function stopBatch() {
  batch.stopping = true;
  invoke("cancel_job");
}

type How = { goal: "shrink"; codec: string; quality: string; height: number } | { goal: "copies"; target: number };
export async function runBatch(queue: number[], how: How) {
  if (batch.running || job.running || !queue.length) return;
  Object.assign(batch, { stage: "running", goal: how.goal, queue, at: 0, saved: 0, finished: 0, skipped: 0, failed: [], stopping: false });
  for (; batch.at < queue.length && !batch.stopping; batch.at++) {
    const item = app.items.find((i) => i.id === queue[batch.at]);
    job.done = 0;
    if (!item || (how.goal === "shrink" && item.favorite)) {
      batch.skipped++;
      continue;
    }
    try {
      if (how.goal === "shrink") {
        batch.current = item.id;
        const size = await invoke<number | null>("shrink_item", { id: item.id, codec: how.codec, quality: how.quality, height: how.height });
        if (size === null) batch.skipped++;
        else {
          batch.saved += item.size - size;
          batch.finished++;
        }
      } else {
        await invoke<Done>("export_clip", { id: item.id, options: { target_mb: how.target }, name: `${label(item)} ${how.target} MB`, replace: false });
        batch.finished++;
      }
    } catch (e) {
      if (String(e) === "cancelled") break;
      batch.failed = [...batch.failed, `${label(item)}: ${exportError(e)}`];
      if (String(e) === "disk-full") break;
    } finally {
      // The list is read again even when the scan finds nothing new, because the file was changed from here.
      await refresh(true);
      app.items = await invoke<Item[]>("list_items").catch(() => app.items);
      batch.current = null;
    }
  }
  Object.assign(batch, { stage: "done", unseen: !batch.open });
}
