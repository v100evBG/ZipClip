import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { applyTheme } from "./theme";
import type { Item, Link, Settings, View } from "./types";

export const app = $state({
  ready: false,
  settings: { folder: null, lang: "en", theme: "system", accent: null } as Settings,
  suggested: null as string | null,
  windowsAccent: "#0078d4",
  region: "en-US",
  items: [] as Item[],
  loaded: false,
  missing: false,
  links: [] as Link[],
  view: "library" as View,
  /** Files the open viewer steps through, and which one is showing. */
  viewer: null as { ids: number[]; id: number } | null,
  toast: null as { text: string; action?: { label: string; run: () => void } } | null,
});

const systemDark = matchMedia("(prefers-color-scheme: dark)");

export function paint() {
  const { theme, accent } = app.settings;
  applyTheme(accent ?? app.windowsAccent, theme === "system" ? systemDark.matches : theme === "dark");
  document.documentElement.lang = app.settings.lang;
}

export async function saveSettings(change: Partial<Settings>) {
  const folderChanged = change.folder !== undefined && change.folder !== app.settings.folder;
  const next = { ...$state.snapshot(app.settings), ...change };
  await invoke("save_settings", { settings: next });
  app.settings = next;
  paint();
  if (folderChanged) {
    app.items = [];
    app.loaded = false;
    await refresh();
  }
}

let refreshing: Promise<void> | null = null;
/** Looks for new files. With `sure`, a look that began earlier doesn't count, because it may have missed a file. */
export async function refresh(sure = false) {
  if (refreshing && !sure) return;
  while (refreshing) await refreshing;
  if (!app.settings.folder) return;
  refreshing = look();
  await refreshing;
}
async function look() {
  try {
    if (!app.loaded) app.items = await invoke<Item[]>("list_items");
    const changed = await invoke<boolean>("rescan");
    if (changed || !app.loaded) app.items = await invoke<Item[]>("list_items");
    app.missing = false;
  } catch {
    app.missing = true;
  } finally {
    app.loaded = true;
    refreshing = null;
  }
}

export async function start() {
  const s = await invoke<{ settings: Settings; suggested_folder: string | null; accent: string | null; region: string }>("startup");
  app.settings = s.settings;
  app.suggested = s.suggested_folder;
  app.windowsAccent = s.accent ?? app.windowsAccent;
  app.region = s.region || "en-US";
  paint();
  systemDark.addEventListener("change", paint);
  await listen<Item>("item", ({ payload }) => replace(payload));
  app.ready = true;
  loadLinks();
  addEventListener("focus", async () => {
    app.windowsAccent = (await invoke<string | null>("windows_accent")) ?? app.windowsAccent;
    paint();
    refresh();
  });
  setInterval(() => { if (!document.hidden) refresh(); }, 60_000);
  await refresh();
}

export function replace(item: Item) {
  const i = app.items.findIndex((x) => x.id === item.id);
  if (i >= 0) app.items[i] = item;
}

export async function loadLinks() {
  app.links = await invoke<Link[]>("list_links");
  if (!app.links.length && app.view === "links") app.view = "library";
}

/** The version makes the player fetch a file again when another one has taken its name. */
export const src = (path: string, { id, size }: Item) => `${convertFileSrc(path)}?v=${id}-${size}`;

let toastTimer = 0;
export function toast(text: string, action?: { label: string; run: () => void }) {
  clearTimeout(toastTimer);
  app.toast = { text, action };
  toastTimer = window.setTimeout(() => (app.toast = null), 7000);
}

export async function setFavorite(item: Item, on: boolean) {
  await invoke("set_favorite", { id: item.id, on });
  replace({ ...item, favorite: on });
}

export async function setReview(ids: number[], value: number) {
  await invoke("set_review", { ids, value });
  const set = new Set(ids);
  for (const i of app.items) if (set.has(i.id)) i.review = value;
}

/** Moves files to the Recycle Bin and returns the ids that are gone. */
export async function recycle(ids: number[]): Promise<number[]> {
  const gone = await invoke<number[]>("recycle_items", { ids });
  const set = new Set(gone);
  app.items = app.items.filter((i) => !set.has(i.id));
  return gone;
}
