import { open } from "@tauri-apps/plugin-dialog";
import { app, saveSettings } from "./app.svelte";

/** Where new clips are saved. */
export const clipsFolder = () => app.settings.clips_folder ?? app.defaultClips;

export async function pickFolder() {
  const folder = await open({ directory: true, defaultPath: app.settings.folder ?? app.suggested ?? undefined });
  if (typeof folder === "string") await saveSettings({ folder });
}
export async function pickClipsFolder() {
  const folder = await open({ directory: true, defaultPath: clipsFolder() });
  if (typeof folder === "string") await saveSettings({ clips_folder: folder });
}
