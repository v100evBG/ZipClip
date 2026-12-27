import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { app, loadLinks, refresh } from "./app.svelte";
import { batch } from "./batch.svelte";
import { filebinName } from "./hosts";
import { exportError } from "./i18n";
import type { Done, Item, Options, Service, Summary } from "./types";

type Kind = "save" | "replace" | "link";
interface Request { item: Item; options: Partial<Options>; trimmed: boolean; summary: Summary | null; /** Something else than a video. */ format?: "gif" | "mp3" | "ogg" | "picture"; width?: number;
  /** Which frame to take when saving a picture. */ at?: number }

/** The one clip being made or shared, and the pop-up about it. It outlives the screens, so work goes on while moving around. */
class Job {
  open = $state(false);
  stage = $state<"ask" | "running" | "done">("done");
  kind = $state<Kind>("save");
  phase = $state<"convert" | "upload">("convert");
  done = $state(0);
  name = $state("");
  error = $state("");
  /** Made for pasting only, not saved among the clips. */
  clipboard = $state(false);
  request = $state.raw<Request | null>(null);
  result = $state.raw<Done | null>(null);
  /** It finished while the pop-up was hidden. */
  unseen = $state(false);
  /** Where a link is uploaded to, what that place is called, and how long tmpfiles keeps it. */
  service = $state<Service>("filebin");
  host = $state("filebin.net");
  seconds = $state(3600);
  running = $derived(this.stage === "running");
}
export const job = new Job();

listen<{ phase: "convert" | "upload"; done: number }>("job", ({ payload }) => {
  job.phase = payload.phase;
  job.done = payload.done;
});

/** Opens the pop-up, or returns false when something else is still being made. Saving asks for a name first, replacing asks to confirm and a link asks where to upload. */
export function ask(kind: Kind, request: Request, name = "") {
  if (job.running) return !(job.open = true);
  if (batch.running) return !(batch.open = true);
  Object.assign(job, { kind, request, name, error: "", result: null, stage: "ask", open: true });
  return true;
}

export function share(service: Service) {
  job.service = service;
  job.host = service === "filebin" ? filebinName() : service === "tmpfiles" ? "tmpfiles.org" : "uguu.me";
  begin();
}

export async function begin(clipboard = false) {
  const { item, options, summary, format, width, at } = job.request!;
  const { kind } = job;
  Object.assign(job, { stage: "running", phase: kind === "link" && (item.kind === "image" || summary?.untouched) ? "upload" : "convert", done: 0, error: "", clipboard });
  try {
    const { name } = job, id = item.id;
    const result = await (
      kind === "link" ? invoke<Done>("share_item", { id, options, service: job.service, seconds: job.seconds })
      : format === "picture" ? invoke<Done>("save_picture", { id, at: at ?? 0, name, clipboard, marks: options.marks ?? [] })
      : format ? invoke<Done>("export_other", { id, options, name, format, width: width ?? 480, clipboard })
      : clipboard ? invoke<Done>("clip_to_clipboard", { id, options, name })
      : invoke<Done>("export_clip", { id, options, name, replace: kind === "replace" }));
    if (result.url) {
      await invoke("copy_text", { text: result.url }).catch(() => {});
      loadLinks();
    } else if (!clipboard) {
      await refresh(true);
      if (kind === "replace") follow(item.id, result);
    }
    Object.assign(job, { result, stage: "done", unseen: !job.open });
  } catch (e) {
    if (String(e) === "cancelled") Object.assign(job, { stage: "done", open: false, request: null });
    // A name can be corrected on the spot.
    else Object.assign(job, { error: exportError(e, { host: job.host }), stage: String(e) === "bad-name" ? "ask" : "done", unseen: !job.open });
  }
}

/** Moves the open viewer from the replaced file to the new one, unless the user has gone elsewhere. */
function follow(id: number, done: Done) {
  const made = app.items.find((i) => i.path === done.path);
  if (!made || app.viewer?.id !== id) return;
  const { ids } = app.viewer;
  app.viewer = { ids: done.original_kept ? [...ids, made.id] : ids.map((i) => (i === id ? made.id : i)), id: made.id };
}
