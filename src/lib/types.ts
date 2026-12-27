export interface Item {
  id: number; path: string; name: string; ext: string; game: string; kind: "video" | "image";
  size: number; taken: number; date_label: string; time_label: string; duration: number;
  width: number; height: number; fps: number; codec: string; hdr: boolean; audio_tracks: number;
  favorite: boolean;
  /** 0 not reviewed, 1 keep, 2 delete */
  review: number;
  /** 0 waiting, 1 ready, 2 unreadable, 3 being read */
  status: number;
  thumb: string | null;
  /** Where the trim handles were left, both 0 for the whole video. */
  trim_start: number; trim_end: number;
  /** The name it was given in SteelSeries Moments, and why Moments recorded it. */
  title: string; event: string;
  /** What each sound track is, "game,chat,mic", or empty when the file doesn't say. */
  tracks: string;
  /** Drawings as JSON, see marks.ts. */
  marks: string;
  tags: number[];
}
export interface Tag { id: number; name: string; color: string }
export interface Highlight { start: number; end: number; /** Noted by Moments, so not a guess. */ known: boolean }
export interface Settings {
  folder: string | null; /** Other folders with recordings. */ more_folders: string[]; lang: "en" | "bg"; theme: "system" | "light" | "dark"; accent: string | null;
  clips_folder: string | null; discord: "free" | "basic" | "nitro"; autoplay: boolean; surprise: "all" | "favorites" | "clips"; check_updates: boolean; update_repo: string; codecs_checked: boolean; filebin_url: string; last_version: string;
}
/** Which video formats Windows can play. */
export interface Codecs { h264: boolean; hevc: boolean; av1: boolean; newest_hevc: boolean }
/** Largest file each kind of Discord account can send, in MB. */
export const DISCORD = { free: 20, basic: 50, nitro: 500 };
export type View = "library" | "review" | "space" | "stats" | "links" | "settings";
export interface Disk { free: number; total: number; drive: string }

export interface Link { id: number; name: string; url: string; size: number; expires: number; date_label: string; shared_label: string | null; state: "active" | "expired" | "deleted"; service: Service }
export type Service = "filebin" | "tmpfiles" | "uguu";
export interface Options {
  start: number; end: number; target_mb: number | null; exact: boolean; volume: number; mic: number; chat: number;
  audio: "auto" | "mix" | "separate" | "game" | "mic" | "none"; codec: "auto" | "h264" | "hevc" | "av1";
  height: number; fps: number; quality: "high" | "normal" | "low";
  marks: Drawn[];
}
/** A drawing ready for FFmpeg. Without a picture it is a blur. */
export interface Drawn { start: number; end: number; x: number; y: number; w: number; h: number; picture: string | null }
export interface Summary { quality: "lossless" | "good" | "soft" | "poor"; height: number; fps: number; bytes: number; untouched: boolean }
export interface Done { name: string; path: string | null; size: number; url: string | null; original_kept: boolean }
