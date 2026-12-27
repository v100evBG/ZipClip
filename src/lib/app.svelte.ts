import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { newerThan } from "./changelog";
import { isClip } from "./format";
import { t, updateError } from "./i18n";
import { applyTheme } from "./theme";
import type { Codecs, Item, Link, Settings, Tag, View } from "./types";

class App {
  ready = $state(false);
  settings = $state<Settings>({ folder: null, more_folders: [], lang: "en", theme: "system", accent: null, clips_folder: null, discord: "free", autoplay: true, surprise: "all", check_updates: true, update_repo: "", codecs_checked: false, filebin_url: "", last_version: "" });
  suggested = $state<string | null>(null);
  /** Where SteelSeries Moments keeps its clips, if it is on this PC. */
  moments = $state<string | null>(null);
  defaultClips = $state("");
  version = $state("");
  updateKey = $state(false);
  codecs = $state<Codecs | null>(null);
  missingCodecs = $derived((["h264", "hevc", "av1"] as const).filter((c) => this.codecs && !this.codecs[c]));
  windowsAccent = $state("#0078d4");
  region = $state("en-US");
  /** Replaced as a whole and never changed in place: watching every field of every clip made big libraries slow. */
  items = $state.raw<Item[]>([]);
  loaded = $state(false);
  missing = $state(false);
  links = $state.raw<Link[]>([]);
  tags = $state.raw<Tag[]>([]);
  view = $state<View>("library");
  /** The change log, when it is open: everything, or what came after the version in `since`. */
  changes = $state.raw<{ since: string | null } | null>(null);
  /** Files the open viewer steps through, and which one is showing. */
  viewer = $state.raw<{ ids: number[]; id: number; /** Opened with Surprise me: always starts playing and offers another surprise. */ play?: boolean } | null>(null);
  toast = $state.raw<{ text: string; action?: { label: string; run: () => void } } | null>(null);
}
export const app = new App();

const systemDark = matchMedia("(prefers-color-scheme: dark)");

export function paint() {
  const { theme, accent } = app.settings;
  applyTheme(accent ?? app.windowsAccent, theme === "system" ? systemDark.matches : theme === "dark");
  document.documentElement.lang = app.settings.lang;
}

export async function saveSettings(change: Partial<Settings>) {
  const folderChanged = (["folder", "clips_folder", "more_folders"] as const).some((k) => change[k] !== undefined && String(change[k]) !== String(app.settings[k]));
  const next = { ...$state.snapshot(app.settings), ...change };
  await invoke("save_settings", { settings: next });
  app.settings = next;
  paint();
  if (folderChanged) {
    app.viewer = null;
    app.items = [];
    // A look at the old folder may still be going, and must not count as the first one at the new folder.
    while (refreshing) await refreshing;
    app.items = [];
    app.loaded = false;
    await refresh(true);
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
  const s = await invoke<{ settings: Settings; suggested_folder: string | null; moments_folder: string | null; accent: string | null; region: string; default_clips: string; version: string; update_key: boolean }>("startup");
  app.settings = s.settings;
  app.suggested = s.suggested_folder;
  app.moments = s.moments_folder;
  app.windowsAccent = s.accent ?? app.windowsAccent;
  app.region = s.region || "en-US";
  app.defaultClips = s.default_clips;
  app.version = s.version;
  app.updateKey = s.update_key;
  paint();
  systemDark.addEventListener("change", paint);
  // Details of new files arrive one by one. Taking them in small groups keeps scrolling smooth.
  let waiting: Item[] = [];
  await listen<Item>("item", ({ payload }) => {
    waiting.push(payload);
    if (waiting.length > 1) return;
    setTimeout(() => {
      const fresh = new Map(waiting.map((i) => [i.id, i]));
      waiting = [];
      app.items = app.items.map((i) => fresh.get(i.id) ?? i);
    }, 150);
  });
  app.ready = true;
  announce();
  findCodecs();
  loadLinks();
  loadTags();
  addEventListener("focus", async () => {
    app.windowsAccent = (await invoke<string | null>("windows_accent")) ?? app.windowsAccent;
    paint();
    refresh();
    // Coming back from installing one: see if it is there now.
    if (app.missingCodecs.length) findCodecs();
  });
  if (app.settings.check_updates) {
    invoke<string | null>("check_updates")
      .then((u) => u && toast(t("updateFound", { v: u }), { label: t("updateNow"), run: installUpdate }))
      .catch(() => {}); // Offline or not set up yet: Settings explains it when asked.
  }
  setInterval(() => { if (!document.hidden) refresh(); }, 60_000);
  await refresh();
}

/** Shows what is new, once, after an update. */
function announce() {
  const { folder, last_version } = app.settings;
  if (last_version === app.version) return;
  // Versions before 0.4.0 didn't note which one ran, and 0.3.2 was the last of those.
  const since = last_version || "0.3.2";
  if (folder && newerThan(since, app.version).length) app.changes = { since };
  saveSettings({ last_version: app.version }).catch(() => {});
}

const findCodecs = () => invoke<Codecs>("installed_codecs").then((c) => (app.codecs = c)).catch(() => {});

/** ZipClip closes, and Setup opens the new version. */
export const installUpdate = () => invoke("install_update").catch((e) => toast(updateError(e)));

export function replace(item: Item) {
  app.items = app.items.map((i) => (i.id === item.id ? item : i));
}

export async function loadLinks() {
  app.links = await invoke<Link[]>("list_links");
}

export async function loadTags() {
  app.tags = await invoke<Tag[]>("list_tags");
}
/** Makes or changes a tag and returns its id. */
export async function saveTag(tag: { id: number | null; name: string; color: string }) {
  const id = await invoke<number>("save_tag", tag);
  await loadTags();
  return id;
}
export async function deleteTag(id: number) {
  await invoke("delete_tag", { id });
  app.items = app.items.map((i) => (i.tags.includes(id) ? { ...i, tags: i.tags.filter((n) => n !== id) } : i));
  await loadTags();
}
export async function setTag(ids: number[], tag: number, on: boolean) {
  await invoke("set_tag", { ids, tag, on });
  const set = new Set(ids);
  app.items = app.items.map((i) => (set.has(i.id) && i.tags.includes(tag) !== on ? { ...i, tags: on ? [...i.tags, tag] : i.tags.filter((n) => n !== tag) } : i));
}

/** Remembers the drawings on a video. */
export async function setMarks(id: number, marks: string) {
  app.items = app.items.map((i) => (i.id === id ? { ...i, marks } : i));
  await invoke("set_marks", { id, marks });
}

/** The version makes the player fetch a file again when another one has taken its name. */
export const src = (path: string, { id, size }: Item) => `${convertFileSrc(path)}?v=${id}-${size}`;

let toastTimer = 0;
export function toast(text: string, action?: { label: string; run: () => void }) {
  clearTimeout(toastTimer);
  app.toast = { text, action };
  toastTimer = window.setTimeout(() => (app.toast = null), action ? 12_000 : 6000);
}

export const setFavorite = (item: Item, on: boolean) => setFavorites([item.id], on);
export async function setFavorites(ids: number[], favorite: boolean) {
  for (const id of ids) await invoke("set_favorite", { id, on: favorite });
  const set = new Set(ids);
  app.items = app.items.map((i) => (set.has(i.id) ? { ...i, favorite } : i));
}

/** Remembers the trim handles, so a half-finished trim is still there later. */
export async function setTrim(id: number, trim_start: number, trim_end: number) {
  app.items = app.items.map((i) => (i.id === id ? { ...i, trim_start, trim_end } : i));
  await invoke("set_trim", { id, start: trim_start, end: trim_end });
}

/** Plays a random video of the kind chosen in Settings. "Next" goes on to another one. */
export function surprise() {
  const from = app.settings.surprise;
  const ids = app.items
    .filter((i) => i.kind === "video" && i.status === 1 && (from === "all" || (from === "favorites" ? i.favorite : isClip(i))))
    .map((i) => i.id);
  if (!ids.length) return toast(t(from === "favorites" ? "surpriseNone" : from === "clips" ? "surpriseNoClips" : "emptyTitle"));
  for (let i = ids.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [ids[i], ids[j]] = [ids[j], ids[i]];
  }
  // Never the one that is already open.
  if (ids.length > 1 && ids[0] === app.viewer?.id) ids.push(ids.shift()!);
  app.viewer = { ids, id: ids[0], play: true };
}

export async function setReview(ids: number[], value: number) {
  await invoke("set_review", { ids, value });
  const set = new Set(ids);
  app.items = app.items.map((i) => (set.has(i.id) ? { ...i, review: value } : i));
}

/** Moves files to the Recycle Bin and returns the ids that are gone. */
export async function recycle(ids: number[]): Promise<number[]> {
  const gone = await invoke<number[]>("recycle_items", { ids });
  const set = new Set(gone);
  app.items = app.items.filter((i) => !set.has(i.id));
  return gone;
}
