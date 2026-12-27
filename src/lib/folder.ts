import { open } from "@tauri-apps/plugin-dialog";
import { app, saveSettings } from "./app.svelte";

/** Where new clips are saved. */
export const clipsFolder = () => app.settings.clips_folder ?? app.defaultClips;

export async function pickFolder() {
  const folder = await open({ directory: true, defaultPath: app.settings.folder ?? app.suggested ?? undefined });
  if (typeof folder === "string") await saveSettings({ folder });
}
/** Adds another folder with recordings next to the main one. */
export async function addFolder(folder?: string) {
  const chosen = folder ?? (await open({ directory: true, defaultPath: app.moments ?? undefined }));
  const { folder: main, more_folders } = app.settings;
  if (typeof chosen !== "string" || [main, ...more_folders].some((f) => f?.toLowerCase() === chosen.toLowerCase())) return;
  await saveSettings({ more_folders: [...more_folders, chosen] });
}
export async function pickClipsFolder() {
  const folder = await open({ directory: true, defaultPath: clipsFolder() });
  if (typeof folder === "string") await saveSettings({ clips_folder: folder });
}
