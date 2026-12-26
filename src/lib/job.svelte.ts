import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { loadLinks } from "./app.svelte";
import { exportError } from "./i18n";
import type { Done } from "./types";

/** The one clip being made or uploaded. It lives outside the screens, so it survives moving around the app. */
export const job = $state({
  /** Which file it belongs to */
  id: 0,
  running: false,
  phase: "convert" as "convert" | "upload",
  done: 0,
  error: "",
  result: null as Done | null,
});

listen<{ phase: "convert" | "upload"; done: number }>("job", ({ payload }) => Object.assign(job, payload));

export async function runJob(id: number, command: string, args: Record<string, unknown>, phase: "convert" | "upload" = "convert"): Promise<Done | null> {
  if (job.running) return null;
  Object.assign(job, { id, running: true, phase, done: 0, error: "", result: null });
  try {
    const result = await invoke<Done>(command, { id, ...args });
    if (result.url) {
      await invoke("copy_text", { text: result.url }).catch(() => {});
      loadLinks();
    }
    job.result = result;
    return result;
  } catch (e) {
    if (String(e) !== "cancelled") job.error = exportError(e);
    return null;
  } finally {
    job.running = false;
  }
}
