import { app } from "./app.svelte";
import { t, type Key } from "./i18n";
import type { Item } from "./types";

// Making a formatter is slow, using one is not.
const made = new Map<string, Intl.NumberFormat>();
function number(region: string, digits: number) {
  const key = region + digits;
  let f = made.get(key);
  if (!f) made.set(key, (f = new Intl.NumberFormat(region, { maximumFractionDigits: digits })));
  return f;
}
const months = { en: new Intl.DateTimeFormat("en-GB", { month: "long", year: "numeric" }), bg: new Intl.DateTimeFormat("bg-BG", { month: "long", year: "numeric" }) };

/** Same units as File Explorer, with this PC's decimal separator. */
export function size(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1000 && i < 4) { bytes /= 1024; i++; }
  const digits = i < 2 || bytes >= 100 ? 0 : 1;
  return `${number(app.region, digits).format(bytes)} ${units[i]}`;
}

export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds)), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

/** A length in words: "3 d 4 h 12 min". */
export function span(seconds: number): string {
  const s = Math.round(seconds), m = Math.floor(s / 60), h = Math.floor(m / 60), d = Math.floor(h / 24);
  const part = (n: number, unit: Key) => (n ? `${n} ${t(unit)}` : "");
  const parts = d ? [part(d, "uDay"), part(h % 24, "uHour"), part(m % 60, "uMin")] : h ? [part(h, "uHour"), part(m % 60, "uMin")] : [part(m, "uMin"), part(s % 60, "uSec")];
  return parts.filter(Boolean).join(" ") || `0 ${t("uSec")}`;
}

export function day(item: Item): string {
  const d = new Date(item.taken * 1000), now = new Date();
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const ago = Math.round((start(now) - start(d)) / 86_400_000);
  return ago === 0 ? t("today") : ago === 1 ? t("yesterday") : item.date_label;
}

export function month(item: Item): string {
  const s = months[app.settings.lang].format(item.taken * 1000);
  return s[0].toUpperCase() + s.slice(1);
}

export function codec(item: Item): string {
  const names: Record<string, string> = { h264: "H.264", hevc: "HEVC", av1: "AV1" };
  return names[item.codec] ?? item.codec.toUpperCase();
}

export function resolution(item: Item): string {
  if (!item.height) return "";
  const h = Math.min(item.width, item.height);
  if (h >= 4320) return "8K";
  if (h >= 2160) return "4K";
  return `${h}p`;
}

export const game = (item: Item) => item.game || t("noGame");
const bucket = (v: number, limits: number[]) => limits.filter((l) => v >= l).length;
const MB = 1024 ** 2;
export const sizeKey = (i: Item) => `s${bucket(i.size, [100 * MB, 1024 * MB, 5120 * MB])}` as Key;
export const lengthKey = (i: Item) => `l${bucket(i.duration, [30, 120, 600])}` as Key;

/** Made with ZipClip, as opposed to a recording. */
export const isClip = (item: Item) => item.path.toLowerCase().startsWith((app.settings.clips_folder ?? app.defaultClips).toLowerCase() + "\\");

const MOMENTS = /^(.+)__\d{4}-\d\d-\d\d__\d\d-\d\d-\d\d(_trim)?(?!\d)(.*)$/;
/**
 * Untouched ShadowPlay and Moments names repeat the date, which is shown anyway, so only the game is displayed,
 * or the title the clip was given in Moments.
 */
export function label(item: Item): string {
  const m = MOMENTS.exec(item.name);
  if (m) return (item.title || (item.game || m[1]) + (m[2] ? ` ${t("sTrimmed")}` : "")) + m[3];
  return item.name.replace(/ \d{4}\.\d\d\.\d\d - [\d.]+(\.DVR)?$/, "");
}

/** What a sound track is. Files that don't say have the game first and then the microphone. */
export const trackKind = (item: Item, i: number) => (item.tracks.split(",")[i] || (i ? "mic" : "game")) as "game" | "chat" | "mic";
export const trackKinds = (item: Item) => Array.from({ length: item.audio_tracks }, (_, i) => trackKind(item, i));
