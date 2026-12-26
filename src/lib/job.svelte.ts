import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { app, loadLinks, refresh } from "./app.svelte";
import { exportError } from "./i18n";
import type { Done, Item, Options, Summary } from "./types";

type Kind = "save" | "replace" | "link" | "picture";
interface Request { item: Item; options: Partial<Options>; trimmed: boolean; summary: Summary | null }

/** The one clip being made or shared, and the pop-up about it. It outlives the screens, so work goes on while moving around. */
class Job {
  open = $state(false);
  stage = $state<"ask" | "running" | "done">("done");
  kind = $state<Kind>("save");
  phase = $state<"convert" | "upload">("convert");
  done = $state(0);
  name = $state("");
  error = $state("");
  request = $state.raw<Request | null>(null);
  result = $state.raw<Done | null>(null);
  /** It finished while the pop-up was hidden. */
  unseen = $state(false);
  running = $derived(this.stage === "running");
}
export const job = new Job();

listen<{ phase: "convert" | "upload"; done: number }>("job", ({ payload }) => {
  job.phase = payload.phase;
  job.done = payload.done;
});

/** Opens the pop-up. Saving asks for a name first and replacing asks to confirm, a link starts right away. */
export function ask(kind: Kind, request: Request, name = "") {
  if (job.running) return void (job.open = true);
  Object.assign(job, { kind, request, name, error: "", result: null, stage: "ask", open: true });
  if (kind === "link") begin();
}

/** Shows a file that is already finished, such as a saved frame. */
export function showResult(item: Item, result: Done) {
  if (job.running) return;
  Object.assign(job, { kind: "picture", request: { item, options: {}, trimmed: false, summary: null }, result, error: "", stage: "done", open: true });
}

export async function begin() {
  const { item, options, summary } = job.request!;
  const { kind } = job;
  Object.assign(job, { stage: "running", phase: kind === "link" && (item.kind === "image" || summary?.untouched) ? "upload" : "convert", done: 0, error: "" });
  try {
    const result = await invoke<Done>(kind === "link" ? "share_item" : "export_clip", {
      id: item.id, options, ...(kind === "link" ? {} : { name: job.name, replace: kind === "replace" }),
    });
    if (result.url) {
      await invoke("copy_text", { text: result.url }).catch(() => {});
      loadLinks();
    } else {
      await refresh(true);
      if (kind === "replace") follow(item.id, result);
    }
    Object.assign(job, { result, stage: "done", unseen: !job.open });
  } catch (e) {
    if (String(e) === "cancelled") Object.assign(job, { stage: "done", open: false, request: null });
    // A name can be corrected on the spot.
    else Object.assign(job, { error: exportError(e), stage: String(e) === "bad-name" ? "ask" : "done", unseen: !job.open });
  }
}

/** Moves the open viewer from the replaced file to the new one, unless the user has gone elsewhere. */
function follow(id: number, done: Done) {
  const made = app.items.find((i) => i.path === done.path);
  if (!made || app.viewer?.id !== id) return;
  const { ids } = app.viewer;
  app.viewer = { ids: done.original_kept ? [...ids, made.id] : ids.map((i) => (i === id ? made.id : i)), id: made.id };
}
