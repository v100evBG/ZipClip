import { open } from "@tauri-apps/plugin-dialog";
import { app, saveSettings } from "./app.svelte";

export async function pickFolder() {
  const folder = await open({ directory: true, defaultPath: app.settings.folder ?? app.suggested ?? undefined });
  if (typeof folder === "string") await saveSettings({ folder });
}
